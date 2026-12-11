#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
probe=research/composition-probes/t116-i9-stage3-recipe
out="target/t116-i9-stage3/run-$(date -u +%Y%m%dT%H%M%SZ)"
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
# Includes preparation, PMU collection, forecast freeze and analysis.
unset FORCED
timeout --kill-after=10s 90m python3 "$probe/physical.py" "$out" > "$out/console.log" 2>&1
