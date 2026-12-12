#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
probe=research/composition-probes/sentinel-tour-paid
out="target/sentinel-tour-paid/run-$(date -u +%Y%m%dT%H%M%SZ)"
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
timeout --kill-after=10s 20m python3 -B "$probe/physical.py" run "$out" > "$out/console.log" 2>&1
