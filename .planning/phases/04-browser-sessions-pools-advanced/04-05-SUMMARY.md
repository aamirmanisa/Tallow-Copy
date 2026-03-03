---
plan: "04-05"
phase: "04-browser-sessions-pools-advanced"
title: "Visual Testing & Trace Recording"
status: complete
duration: "~25min"
tasks_completed: 2
tasks_total: 2
tests_added: 31
tests_total: 2411
self_check: PASSED
---

# Plan 04-05: Visual Testing & Trace Recording

## Accomplishments

### Task 1: Screenshots, PDF, pixel diff, baselines
- `capture_screenshot` with full-page and element-level via CDP `Page.captureScreenshot`
- `generate_pdf` via CDP `Page.printToPDF` with configurable margins/format
- `pixel_diff` with per-channel threshold comparison using `png` crate decoder
- `BaselineManager` with SHA-256 content hashing and SQLite manifest storage
- Handles RGBA, RGB, Grayscale, GrayscaleAlpha PNG color types
- 15 tests

### Task 2: Trace recording and HTML viewer
- `TraceRecorder` captures actions, screenshots, and network events
- ZIP archive export with `actions.jsonl`, `network.jsonl`, `screenshots/NNNN.png`, `metadata.json`
- Embedded HTML viewer with timeline, screenshot preview, and network panels
- `open_trace_viewer` extracts to temp dir with platform-specific browser opener
- 16 tests

## Commits
- `16e5392`: feat(04-05): screenshots, PDF generation, pixel diff, and baseline management
- `58bd4b2`: feat(04-05): trace recording module with ZIP archive and HTML viewer

## Key Files
- `src/browser/visual.rs` (855 lines)
- `src/browser/trace.rs` (784 lines)
- `Cargo.toml` (+png = "0.17")

## Requirements
- BRVS-01: Full-page screenshots ✓
- BRVS-02: Element-level screenshots ✓
- BRVS-03: PDF generation ✓
- BRVS-04: Pixel diff with threshold ✓
- BRVS-05: Visual baselines ✓
- BRTD-02: Trace recording ✓
- BRTD-03: Trace viewer ✓

## Decisions
- PNG decoding handles 4 color types (RGBA, RGB, Grayscale, GrayscaleAlpha)
- Pixel diff threshold per-channel (R, G, B, A independently)
- Baseline manifest uses SHA-256 content hashing
- Trace ZIP uses JSONL for streaming-friendly format
- HTML viewer uses vanilla JS (no framework dependency)
