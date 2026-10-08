#!/usr/bin/env python3
"""Run the Nixe/Tallow Phase Autopilot immediately, phase-by-phase.

This wrapper intentionally invokes Hermes one phase at a time using the
self-contained prompt in .hermes/prompts/nixe-phase-autopilot.md. It stops if:
- no pending phases remain;
- any phase is blocked;
- a Hermes invocation fails;
- a phase run returns without changing the selected phase status.
"""

from __future__ import annotations

import datetime as _dt
import re
import subprocess
import sys
import time
from pathlib import Path

import yaml

ROOT = Path("/mnt/personal/Nixe")
MANIFEST = ROOT / ".hermes/phase-autopilot.yaml"
PROMPT_FILE = ROOT / ".hermes/prompts/nixe-phase-autopilot.md"
LOG_DIR = ROOT / ".hermes/autopilot-runs"
MAX_PHASES = 16
PHASE_TIMEOUT_SECONDS = 3 * 60 * 60
MAX_RATE_LIMIT_RETRIES = 8
DEFAULT_RATE_LIMIT_SLEEP_SECONDS = 15 * 60


def now() -> str:
    return _dt.datetime.now().astimezone().isoformat(timespec="seconds")


def load_cfg() -> dict:
    return yaml.safe_load(MANIFEST.read_text())


def phase_statuses(cfg: dict) -> dict[str, str]:
    return {p["id"]: str(p.get("status", "pending")) for p in cfg.get("phases", [])}


def first_pending(cfg: dict) -> dict | None:
    for phase in cfg.get("phases", []):
        if phase.get("status", "pending") == "pending":
            return phase
    return None


def blocked_phases(cfg: dict) -> list[dict]:
    return [p for p in cfg.get("phases", []) if str(p.get("status", "")).startswith("blocked_")]


def rate_limit_sleep_seconds(output: str) -> int | None:
    lowered = output.lower()
    if "http 429" not in lowered and "rate limited" not in lowered and "usage limit" not in lowered:
        return None
    matches = [int(m) for m in re.findall(r"resets_in_seconds['\"]?\s*:\s*(\d+)", output)]
    if matches:
        return max(60, min(max(matches) + 30, 4 * 60 * 60))
    return DEFAULT_RATE_LIMIT_SLEEP_SECONDS


def run_hermes_phase(prompt: str, phase_id: str, emit, log) -> subprocess.CompletedProcess[str]:
    cmd = [
        "hermes",
        "chat",
        "-s",
        "subagent-driven-development",
        "-t",
        "terminal,file,delegation",
        "-q",
        prompt,
    ]
    emit("command=" + " ".join(cmd[:7]) + " <prompt>")
    rate_limit_attempt = 0
    while True:
        try:
            proc = subprocess.run(
                cmd,
                cwd=ROOT,
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                timeout=PHASE_TIMEOUT_SECONDS,
            )
        except subprocess.TimeoutExpired as exc:
            emit(f"ERROR: phase {phase_id} timed out after {PHASE_TIMEOUT_SECONDS}s")
            if exc.stdout:
                print(exc.stdout, file=log, flush=True)
            raise

        sleep_for = rate_limit_sleep_seconds(proc.stdout or "")
        if sleep_for is None:
            return proc

        rate_limit_attempt += 1
        emit(f"RATE_LIMIT: phase {phase_id} hit provider limit; attempt {rate_limit_attempt}/{MAX_RATE_LIMIT_RETRIES}; sleeping {sleep_for}s before retry")
        print("\n===== RATE LIMITED OUTPUT BEGIN " + phase_id + " =====\n", file=log, flush=True)
        print(proc.stdout or "", file=log, flush=True)
        print("\n===== RATE LIMITED OUTPUT END " + phase_id + " =====\n", file=log, flush=True)
        if rate_limit_attempt >= MAX_RATE_LIMIT_RETRIES:
            emit(f"STOP: phase {phase_id} exceeded rate-limit retry budget")
            return proc
        time.sleep(sleep_for)


def main() -> int:
    LOG_DIR.mkdir(parents=True, exist_ok=True)
    run_log = LOG_DIR / f"phase-autopilot-loop-{_dt.datetime.now().strftime('%Y%m%d-%H%M%S')}.log"

    with run_log.open("w", encoding="utf-8") as log:
        def emit(msg: str) -> None:
            line = f"[{now()}] {msg}"
            print(line, flush=True)
            print(line, file=log, flush=True)

        emit("Nixe/Tallow Phase Autopilot immediate loop starting")
        emit(f"root={ROOT}")
        emit(f"manifest={MANIFEST}")
        emit(f"prompt={PROMPT_FILE}")
        emit(f"loop_log={run_log}")

        if not MANIFEST.exists():
            emit("ERROR: manifest missing")
            return 2
        if not PROMPT_FILE.exists():
            emit("ERROR: prompt missing")
            return 2

        for index in range(1, MAX_PHASES + 1):
            cfg_before = load_cfg()
            blocked = blocked_phases(cfg_before)
            if blocked:
                emit("STOP: blocked phase present before next run: " + ", ".join(f"{p['id']}={p.get('status')}" for p in blocked))
                return 3

            phase = first_pending(cfg_before)
            if not phase:
                emit("ALL PHASES COMPLETE: no pending phase remains")
                return 0

            phase_id = phase["id"]
            statuses_before = phase_statuses(cfg_before)
            emit(f"RUN {index}: starting phase {phase_id}")

            prompt = PROMPT_FILE.read_text()
            try:
                proc = run_hermes_phase(prompt, phase_id, emit, log)
            except subprocess.TimeoutExpired:
                return 4

            emit(f"phase {phase_id} hermes_exit={proc.returncode}")
            print("\n===== HERMES OUTPUT BEGIN " + phase_id + " =====\n", file=log, flush=True)
            print(proc.stdout or "", file=log, flush=True)
            print("\n===== HERMES OUTPUT END " + phase_id + " =====\n", file=log, flush=True)

            if proc.returncode != 0:
                emit(f"STOP: Hermes invocation failed for {phase_id}")
                return proc.returncode or 5

            cfg_after = load_cfg()
            statuses_after = phase_statuses(cfg_after)
            after_status = statuses_after.get(phase_id, "missing")
            emit(f"phase {phase_id} status_after={after_status}")

            if after_status == "pending" and statuses_after == statuses_before:
                emit(f"STOP: phase {phase_id} did not change status; avoiding infinite loop")
                return 6

            if str(after_status).startswith("blocked_"):
                emit(f"STOP: phase {phase_id} blocked with status {after_status}")
                return 7

            if after_status != "accepted":
                emit(f"STOP: phase {phase_id} ended with non-accepted status {after_status}")
                return 8

            emit(f"phase {phase_id} accepted; continuing immediately to next pending phase")

        emit(f"STOP: reached MAX_PHASES={MAX_PHASES}")
        return 9


if __name__ == "__main__":
    raise SystemExit(main())
