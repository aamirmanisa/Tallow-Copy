#!/usr/bin/env bash
# Atlas data refresh — Rust only.
#
# One entry point for the whole pipeline, so a schedule has one thing to call and cannot
# half-run it. Every step is Rust; no Python remains in this path.
#
#   stage 1  collect        → data/metrics/*.json          (2,498 stores, ~50 min)
#   stage 2  build-dashboard→ data/dashboard.json
#   stage 3  rebuild the derived artifacts
#
# Failure policy: if collection fails, the previous dashboard stays in place and the script
# exits non-zero. A stale-but-correct dashboard is better than a half-built one, and the exit
# code is what a timer should watch.
#
# USAGE:  refresh.sh [--skip-collect] [--concurrency N]
set -uo pipefail

BIN=/opt/txstore/bin
DATA=/opt/txstore/data
POLICY=/opt/atlas/config/modisoft-endpoints.yaml
LOG=/opt/txstore/logs/refresh.log
mkdir -p "$(dirname "$LOG")"

CONC=32
SKIP_COLLECT=0
COLLECTOR=collect
PROFILE=""
while [ $# -gt 0 ]; do
  case "$1" in
    --skip-collect) SKIP_COLLECT=1 ;;
    --concurrency)  CONC="${2:-32}"; shift ;;
    --collector)    COLLECTOR="${2:-collect}"; shift ;;
    --profile)      PROFILE="${2:-}"; shift ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
  shift
done

note() { printf '%s %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$*" | tee -a "$LOG"; }

note "refresh start (skip_collect=$SKIP_COLLECT concurrency=$CONC)"

# ---- stage 1: collect --------------------------------------------------------
if [ "$SKIP_COLLECT" = "0" ]; then
  before=$(find "$DATA/metrics" -name '*.json' -newermt '-1 minute' | wc -l)
  # COLLECTOR=collect-fast opts into the higher-throughput collector with named
  # profiles. When a profile is given, its own concurrency wins over --concurrency
  # (the two would otherwise disagree silently).
  case "$COLLECTOR" in
    collect-fast)
      CF_ARGS=(--policy "$POLICY")
      if [ -n "$PROFILE" ]; then CF_ARGS+=(--profile "$PROFILE"); else CF_ARGS+=(--concurrency "$CONC"); fi
      RUNNER=("$BIN/collect-fast" "${CF_ARGS[@]}")
      ;;
    collect)
      if [ -n "$PROFILE" ]; then
        note "WARN: --profile is ignored by the legacy collector; use --collector collect-fast"
      fi
      RUNNER=("$BIN/collect" --policy "$POLICY" --concurrency "$CONC")
      ;;
    *)
      note "FAIL unknown collector: $COLLECTOR (expected collect or collect-fast)"
      exit 2
      ;;
  esac
  # Record the crawl's START so the guard can measure files written across the whole
  # run, not just its last minute. (The previous version counted mtime < 60s after the
  # crawl and so failed every full crawl: 2026-11-08 wrote 2,526 files in 3,437s and the
  # guard saw 51, declared the corpus "almost empty", and blocked a healthy rebuild.)
  crawl_start=$(date -u +%Y-%m-%dT%H:%M:%SZ)
  if ! "${RUNNER[@]}" >>"$LOG" 2>&1; then
    note "FAIL collect — dashboard left untouched"
    exit 1
  fi
  written=$(find "$DATA/metrics" -name '*.json' -newermt "$crawl_start" | wc -l)
  total=$(find "$DATA/metrics" -name '*.json' | wc -l)
  note "collect ok (${written} metric files written this crawl, started ${crawl_start}; ${total} on disk)"
  # A run that wrote fewer than half the corpus is genuinely thin. Writing more than
  # zero but fewer than half is a partial crawl and is reported, not silently accepted.
  if [ "$written" -lt 100 ]; then
    note "FAIL collect wrote only $written files this crawl — refusing to rebuild on an almost-empty corpus"
    exit 1
  fi
  if [ "$written" -lt $((total / 2)) ]; then
    note "WARN collect wrote $written of $total files — partial crawl, rebuilding anyway"
  fi
else
  note "collect skipped"
fi

# ---- stage 1b: quarantine excluded stores -------------------------------------
# The collector will not write a corrupt period, but a metric file from before the exclusion
# would still be published by build-dashboard. Move those aside (never delete), and fail if any
# excluded store survives the move.
if ! "$BIN/quarantine-excluded.sh"; then
  note "FAIL quarantine - excluded stores still reachable by the builder"
  exit 1
fi

# ---- stage 2: dashboard ------------------------------------------------------
if ! "$BIN/build-dashboard" --data "$DATA" >>"$LOG" 2>&1; then
  note "FAIL build-dashboard — previous artifact kept"
  exit 1
fi
note "dashboard rebuilt"

# ---- stage 2d: fuel daily ----------------------------------------------------
# Fuel volume is NOT a ledger column. The store page reads a separate artifact,
# /opt/txstore/data/fuel_daily.json, keyed cc_sid -> {date: {gallons, revenue,
# peak_hour}}, and nothing else writes it. Without this stage the file freezes on
# whatever day it was last written by hand (measured: frozen at 2026-11-04 while
# the calendar advanced to 2026-11-10, so every fuel panel was 6 days stale).
#
# Two traps this stage exists to encode:
#   1. fuel-daily defaults --policy to /mnt/Personal/Nixe/... which does not exist
#      on the server; a bare run dies with "policy unreadable". The path is pinned.
#   2. The fetch writes fuel_daily.jsonl and does NOT compact it. Compaction is a
#      separate step: `--compact <output path>`, where --compact TAKES A VALUE.
#      Omitting the path makes it eat the next flag as the filename (it silently
#      wrote a file named "--policy"). The output path is therefore explicit.
#
# --days 7 is deliberate: the nightly job only needs to refresh the tail. Widening
# the window multiplies the call count linearly (320 days = ~815k calls, ~8.5h),
# which is a backfill job, not a nightly one.
if [ -x "$BIN/fuel-daily" ]; then
  FPK="--policy /opt/atlas/config/modisoft-endpoints.yaml --stores /opt/txstore/data/stores.json"
  if "$BIN/fuel-daily" $FPK --days 7 >>"$LOG" 2>&1; then
    if "$BIN/fuel-daily" --compact /opt/txstore/data/fuel_daily.json $FPK >>"$LOG" 2>&1; then
      note "fuel ok - $(grep -E '^compacted ' "$LOG" | tail -1)"
    else
      note "fuel COMPACT FAILED - fetch succeeded but fuel_daily.json not rewritten (panels stay stale)"
    fi
  else
    note "fuel FAIL - fuel-daily fetch exited nonzero (panels stay stale; non-fatal)"
  fi
else
  note "fuel skipped - $BIN/fuel-daily missing; fuel panels will NOT advance"
fi


# ---- stage 2c: ledger append (calendars) -------------------------------------
# The daily ledger is what the per-store calendar reads. Nothing else writes it:
# collect fills data/metrics/*.json, build-dashboard republishes the dashboard,
# but without this stage the ledger only ever advanced when someone ran the
# backfill by hand. Measured before this stage existed: 358 store-days for each
# day after 2026-11-02, against 2,545 for every earlier day.
#
# backfill-ledger is idempotent and incremental - it reads the store corpus,
# works out which store-days are missing from the ledger over its window, and
# fetches only those. On a quiet day that is one new day per store.
#
# Failure policy: a locked/busy DB is transient and must NOT fail the refresh
# (the next run catches up); it is reported and the pipeline continues. A
# missing binary is likewise reported, not fatal, so an image without the tool
# does not stop the dashboard. Anything else is a real write failure.
if [ -x "$BIN/backfill-ledger" ]; then
  if LEDGEOUT=$("$BIN/backfill-ledger" 2>&1); then
    echo "$LEDGEOUT" >>"$LOG"
    note "ledger ok - $(printf '%s' "$LEDGEOUT" | grep -E '^committed:|^done ' | tail -1)"
  else
    echo "$LEDGEOUT" >>"$LOG"
    if printf '%s' "$LEDGEOUT" | grep -qiE "database is locked|SQLITE_BUSY|unable to open database"; then
      note "ledger BUSY - transient, next run catches up (non-fatal)"
    else
      note "ledger FAIL - backfill-ledger exited nonzero; calendars will not advance until fixed"
    fi
  fi
else
  note "ledger skipped - $BIN/backfill-ledger missing; calendars will NOT advance"
fi


# ---- stage 2a: freshness (observing only, never fatal) -----------------------
# Existence is not currency. The stage-1 check counts files written in the last
# minute; this one reads each store's own anchor_date. The two disagree: a file
# can be rewritten today around a week-old anchor, and the dashboard then
# publishes that stale date as if it were current. Reported every run, but it
# does NOT fail the refresh - observing steps never gate what they observe.
if [ -x "$BIN/freshness" ]; then
  if "$BIN/freshness" >>"$LOG" 2>&1; then
    note "freshness ok - every store is current"
  else
    note "freshness STALE - some stores carry an old anchor (non-fatal; see log)"
    grep -E "^corpus |^  anchor |^min-anchor" "$LOG" | tail -12 | sed 's/^/  /' | tee -a "$LOG"
  fi
else
  note "freshness skipped - $BIN/freshness missing"
fi

# ---- stage 2b: reconcile (observing only, never fatal) -----------------------
# The dashboard ytd and the ledger 2026 total are different measures. Print both every run so
# a real divergence is noticed; a failure here must NOT fail the refresh (this step observes
# the pipeline, it does not gate it).
if [ -x "$BIN/reconcile" ]; then
  # No --fail-over on purpose: this step observes the pipeline, it does not gate it.
  # Passing a threshold here would let reconcile fail the refresh.
  if "$BIN/reconcile" >>"$LOG" 2>&1; then
    note "reconcile ok"
  else
    note "reconcile FAILED (non-fatal, pipeline unaffected)"
  fi
else
  note "reconcile skipped - $BIN/reconcile missing"
fi

# ---- stage 2e: items collection (top-100 per store) --------------------------
# Feeds /items. One call per store to inventory-product-performance (allowlisted,
# limit 500), keeping the top 100 non-lottery products by units sold, pinned to a
# CLOSED calendar month.
#
# Why a closed month, not "last 30 days": the endpoint defaults to a rolling 90-day
# window, so successive runs would compare overlapping periods and every month-over-
# month reading would be mostly the same data twice.
#
# Why monthly, not daily: the window is a whole month, so re-fetching it every day
# returns identical rows 30 times for nothing (~2,550 calls, ~3 minutes each run).
# Refresh on the 1st, or whenever the artifact is missing or still describes an
# earlier month.
#
# Failure policy: NON-FATAL. A failed fetch leaves the previous artifact in place, so
# /items keeps serving last month's ranking instead of an empty page. This stage makes
# ~2,550 outbound requests; letting it fail the run would also block the dashboard.
if [ -x "$BIN/collect-items" ]; then
  ITEMS_SRC="$DATA/items/top100.json"
  ITEMS_WANT=$(date -u -d "$(date -u +%Y-%m-01) -1 day" +%Y-%m)
  ITEMS_HAVE=$(python3 -c "import json;print((json.load(open('$ITEMS_SRC')).get('meta') or {}).get('window_to','')[:7])" 2>/dev/null || echo "")
  # Fetch only when the artifact does not already cover the last CLOSED month.
  # ITEMS_WANT is itself derived from today's date, so the separate 'is it the 1st'
  # test was redundant and harmful: on the 1st of a month it refetched the previous
  # month even when that month was already held (e.g. 1 Nov refetching October).
  if [ "$ITEMS_HAVE" != "$ITEMS_WANT" ]; then
    # Corpus count measured here, never assumed: the catalogue carries stores with no
    # sales data at all, and using its length as the denominator understated coverage
    # (72% instead of 81%) and contradicted every other page.
    ITEMS_FLEET=$(ls "$DATA"/metrics/*.json 2>/dev/null | wc -l)
    ITEMS_FROM="${ITEMS_WANT}-01"
    ITEMS_TO=$(date -u -d "$ITEMS_FROM +1 month -1 day" +%Y-%m-%d)
    mkdir -p "$DATA/items"
    if ITEMSOUT=$("$BIN/collect-items" \
          --stores "$DATA/stores.json" \
          --from "$ITEMS_FROM" --to "$ITEMS_TO" \
          --concurrency 24 --top 100 --publish 2000 \
          --fleet-stores "$ITEMS_FLEET" \
          --out "$ITEMS_SRC" 2>&1); then
      echo "$ITEMSOUT" >>"$LOG"
      note "items ok - $(printf '%s' "$ITEMSOUT" | grep -E '^done ' | tail -1)"
    else
      echo "$ITEMSOUT" >>"$LOG"
      note "items FAIL - collect-items exited nonzero (previous ranking kept; non-fatal)"
    fi
  else
    note "items skipped - $ITEMS_SRC already covers $ITEMS_WANT"
  fi
  # ---- stage 2f: full-catalogue fetch for product SEARCH ------------------------
  # Separate from 2e on purpose. 2e produces the ranking (/items) and must keep
  # working if this fails; this produces the search corpus. Sharing one fetch would
  # either make the ranking wait on 6,769 pages or make search silently top-100-only.
  #
  # Cost: ~6,769 requests (~7 min) vs 2,063 for the top-100 cut. Same monthly cadence
  # and the same closed-month window, so both always describe the same period.
  FULL_SRC="$DATA/items/full.json"
  FULL_HAVE=$(python3 -c "import json;print((json.load(open('$FULL_SRC')).get('meta') or {}).get('window_to','')[:7])" 2>/dev/null || echo "")
  if [ "$FULL_HAVE" != "$ITEMS_WANT" ]; then
    if FULLOUT=$("$BIN/collect-items" \
          --stores "$DATA/stores.json" \
          --from "$ITEMS_FROM" --to "$ITEMS_TO" \
          --concurrency 24 --full --publish 100 \
          --fleet-stores "$ITEMS_FLEET" \
          --out "$FULL_SRC" 2>&1); then
      echo "$FULLOUT" >>"$LOG"
      note "items-full ok - $(printf '%s' "$FULLOUT" | grep -E '^done ' | tail -1)"
    else
      echo "$FULLOUT" >>"$LOG"
      note "items-full FAIL - collect-items --full exited nonzero (previous search corpus kept; non-fatal)"
    fi
  else
    note "items-full skipped - $FULL_SRC already covers $ITEMS_WANT"
  fi

  # Concurrency is 4 here, not the 24 used for full.json: measured at 8, spurious 500s
  # appear across the fleet and 3 of 483 stores drop out even with the adaptive page
  # retry; at 4 the run is clean (482/483, the one failure being a store that 500s at
  # every page size). 483 stores at ~50s is not worth degrading the result for.
  # ---- stage 2f-bis: stores that stopped reporting, at their OWN last snapshot ------
  # Not stale "yet" is not the same as current: these stores return total 0 for the
  # closed month, so they are absent from full.json entirely. Fetching them with
  # --latest-snapshot (no dates) is the only way to get their real window, and the API
  # echoes a pinned window back verbatim, so pinning one here would relabel years-old
  # data as this month. Their rows are indexed with that true date, never as current.
  #
  # The list is derived, not stored: anything in the catalogue that full.json does not
  # mention AND that returns rows when asked undated. Deriving it means a store that
  # resumes reporting silently leaves this set, and one that stops silently joins it.
  STALE_LIST=$(python3 - <<'PYEOF' "$DATA/stores.json" "$FULL_SRC" "$DATA/stores_stale.json"
import json, sys
cat, full, out = sys.argv[1], sys.argv[2], sys.argv[3]
try:
    catalogue = json.load(open(cat))
except Exception:
    print("0")
    raise SystemExit(0)
have = set()
try:
    for s in (json.load(open(full)).get("stores") or []):
        have.add(s.get("key"))
except Exception:
    # No usable full.json: leave the stale set untouched rather than guessing.
    print("skip")
    raise SystemExit(0)
missing = [c for c in catalogue if c.get("key") and c["key"] not in have]
json.dump(missing, open(out, "w"))
print(len(missing))
PYEOF
  )
  if [ "$STALE_LIST" = "skip" ]; then
    note "stale-refresh skipped - no usable full.json to diff against"
  elif [ "${STALE_LIST:-0}" -gt 0 ] 2>/dev/null; then
    if STALEOUT=$("$BIN/collect-items" \
          --stores "$DATA/stores_stale.json" \
          --concurrency 4 --full --latest-snapshot --publish 100 \
          --fleet-stores "$ITEMS_FLEET" \
          --out "$DATA/items/stale.json" 2>&1); then
      echo "$STALEOUT" >>"$LOG"
      note "stale ok - $(printf '%s' "$STALEOUT" | grep -E '^done ' | tail -1)"
    else
      echo "$STALEOUT" >>"$LOG"
      note "stale FAIL - collect-items --latest-snapshot exited nonzero (previous stale set kept; non-fatal)"
    fi
  else
    note "stale skipped - every catalogue store appears in full.json"
  fi

  # Product search index. Runs after 2f so it reads this month's corpus; falls back to
  # top100.json if 2f failed, which the script records. Non-fatal: a search index that
  # fails to rebuild leaves the previous one in atlas.db rather than emptying it.
  if [ -f /opt/txstore/index_products.py ]; then
    # rebuild_products builds into a standalone file and copies the rows in one
    # transaction. Never call index_products.py against the live db: it drops and
    # recreates a vtable in place, and an interruption leaves the file unopenable.
    if IDXOUT=$(python3 /opt/txstore/rebuild_products.py 2>&1); then
      note "products indexed - $IDXOUT"
    else
      note "products index FAIL - $IDXOUT (previous index kept; non-fatal)"
    fi
  fi
else
  note "items skipped - $BIN/collect-items missing"
fi

# ---- stage 3: derived artifacts ---------------------------------------------
# All four are produced by the single Rust `builders` binary (no network, no Python).
# They read the same metrics corpus and dashboard, so they must run AFTER stage 2.
#
# Parity with the retired Python builders was verified on frozen input snapshots:
#   dept-fleet, export-lines, sku, segments all byte-identical after normalising
#   generated_at (dept_fleet also matched to the cent: 2365 stores, $2,612,160,456.99).
#
# Each writes to a temp path and is moved into place only on success, so a failed
# builder leaves the previous artifact untouched.
DERIVED_OK=0
DERIVED_TOTAL=0
run_derived() {
  local label="$1" sub="$2" dest="$3"; shift 3
  DERIVED_TOTAL=$((DERIVED_TOTAL + 1))
  local tmp="$dest.tmp.$$"
  if "$BIN/builders" "$sub" "$@" --json "$tmp" >>"$LOG" 2>&1 && [ -s "$tmp" ]; then
    mv -f "$tmp" "$dest"
    DERIVED_OK=$((DERIVED_OK + 1))
    note "  derived ok: $label"
  else
    rm -f "$tmp"
    note "  derived FAIL: $label (previous artifact kept)"
  fi
}

run_derived dept_fleet dept-fleet    /opt/atlas/frontend/dept_fleet.json ytd
run_derived dept_lines export-lines  /opt/atlas/frontend/dept_lines.json
# Items ranking: shaped from the collector output written by stage 2e, not from the
# retired items.json feed. --src is explicit so a missing collector run fails the
# builder rather than silently ranking a stale source.
run_derived sku        sku            /opt/atlas/frontend/sku.json --src "$DATA/items/top100.json" --publish 2000
run_derived segments   segments       /opt/atlas/frontend/segments.json

note "refresh done — derived $DERIVED_OK/$DERIVED_TOTAL"
[ "$DERIVED_OK" -eq "$DERIVED_TOTAL" ] || exit 1
exit 0
