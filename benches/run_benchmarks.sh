#!/bin/bash
# Run Tallow compiler performance benchmarks.
#
# Usage:
#   bash benches/run_benchmarks.sh            # debug build (slower but catches issues)
#   bash benches/run_benchmarks.sh --release  # release build (production numbers)

set -e

PROFILE="${1:---release}"
echo "=== Tallow Compiler Benchmarks ==="
echo "Profile: $PROFILE"
echo ""

cd "$(dirname "$0")/.."
RUST_MIN_STACK=8388608 cargo test --test compiler_bench $PROFILE -- --nocapture 2>&1 | grep -E '^\s+(lexer|parser|interp|blake3|aes|chacha|pipeline)/|throughput:'

echo ""
echo "=== Done ==="
