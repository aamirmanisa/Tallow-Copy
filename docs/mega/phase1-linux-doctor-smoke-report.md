# Phase 1 Linux/CachyOS Doctor + Smoke Gate Report

Timestamp: 2026-06-12 05:12 CDT
Target: Linux/CachyOS (`Linux Aamir-cachyos 6.18.33-2-cachyos-lts x86_64`)

## Summary

Phase 1 Linux/CachyOS runtime/toolchain verification is now green.

Implemented and verified:

- Native non-Windows `tallow doctor` in `src/main.rs`.
- Linux/CachyOS smoke ladder in `scripts/phase1_smoke_ladder.py`.
- Updated operator docs:
  - `docs/operations/tallow-doctor.md`
  - `docs/operations/phase1-smoke-ladder.md`

The default smoke ladder is non-live: it forces `TALLOW_RUN_BROWSER_LIVE_TESTS=0` for targeted browser tests even if the parent shell exported the live-test opt-in flag.

## Verification commands

```bash
python3 -m py_compile scripts/phase1_smoke_ladder.py && cargo check --locked
```

Result: exit `0`.

```bash
cargo build --locked --bin tallow >/tmp/tallow-build.log 2>&1 && ./target/debug/tallow doctor
```

Result: exit `0`.

Doctor summary:

```text
Summary: pass=12 warn=0 fail=0
Report: /mnt/Personal/Nixe/artifacts/doctor/tallow_doctor_report.json
```

Fresh-shell smoke ladder, deliberately with the live-browser opt-in variable set to prove the script suppresses accidental live browser launch:

```bash
env -i HOME="$HOME" USER="$USER" PATH="/usr/local/sbin:/usr/local/bin:/usr/bin:/bin" SHELL="/bin/bash" TERM="${TERM:-dumb}" \
  bash --noprofile --norc -lc 'cd /mnt/Personal/Nixe && TALLOW_RUN_BROWSER_LIVE_TESTS=1 python3 scripts/phase1_smoke_ladder.py'
```

Result: exit `0`.

Smoke ladder summary:

```text
Summary: pass=17 warn=0 fail=0
Report: /mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json
```

Verified rungs included:

- `uname -a`
- `/usr/bin/cargo --version`
- `/usr/bin/rustc --version`
- `/usr/bin/git --version`
- `/usr/bin/node --version`
- `/usr/bin/npm --version`
- `cargo check --locked`
- `cargo build --locked --bin tallow`
- `cargo test --locked --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture`
- `cargo test --locked --test browser_flow_runtime_integration -- --nocapture --test-threads=1`
- `target/debug/tallow --version`
- `target/debug/tallow version`
- `target/debug/tallow doctor`
- `target/debug/tallow check examples/hello_simple.tl`
- `target/debug/tallow run examples/hello_simple.tl`
- `target/debug/tallow browser path`

## Key observed outputs

- `cargo`: `cargo 1.96.0 (30a34c682 2026-05-25)`
- `rustc`: `rustc 1.96.0 (ac68faa20 2026-05-25)`
- `git`: `git version 2.54.0`
- `node`: `v26.1.0`
- `npm`: `11.16.0`
- `tallow --version`: `tallow 0.4.0`
- `tallow version`: `tallow 0.4.0`, platform `linux`, arch `x86_64`
- `tallow check examples/hello_simple.tl`: `check passed: 2 items, 0 warning(s)`
- `tallow run examples/hello_simple.tl`: `30` then `big`
- `tallow browser path`: `/usr/bin/chromium`
- browser version in doctor report: `Chromium 149.0.7827.53 Arch Linux`

## Review gates

- Spec compliance review: PASS.
- Follow-up quality review after fixes: APPROVED.

Quality fixes made after first review:

- Smoke ladder uses locked Cargo commands.
- Smoke ladder forces non-live browser test env for default Phase 1 gate.
- Rust doctor command probes have timeouts.
- Rust doctor report writes atomically via temp file + rename.

## Gate decision

Closed for Linux/CachyOS Phase 1 runtime/toolchain/smoke stabilization:

- `BLK-002`: closed.
- `BLK-004`: closed.
- `BLK-005`: closed for Phase 1 browser discovery/path proof; live browser launch remains an explicit later/opt-in gate.
- `BLK-006`: closed.
- `BLK-020`: remains closed.

Next phase can begin with Phase 2 contract consolidation, while later P1/P2 production-readiness blockers remain open for their owning phases.
