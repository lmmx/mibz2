#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
probe=research/composition-probes/t116-k4-l2-miss-price-recipe
out="target/t116-k4-l2-miss-price/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir -p "$(dirname "$out")"
mkdir "$out"
git rev-parse HEAD > "$out/commit.txt"
finish() {
    rc=$?
    if [[ ! -s "$out/outcome.txt" ]]; then
        echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"
    fi
    bash bench/bundle.sh "$out" || rc=1
    exit "$rc"
}
trap finish EXIT
# Single-core K=4 build, parity check, PMU calibration, 12 rounds and offline scoring.
unset FORCED
timeout --kill-after=10s 30m python3 "$probe/physical.py" "$out" > "$out/console.log" 2>&1
