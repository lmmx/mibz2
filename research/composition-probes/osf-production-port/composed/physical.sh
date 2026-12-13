#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
probe=research/composition-probes/osf-production-port/composed
out="target/osf-pshl-composed/run-$(date -u +%Y%m%dT%H%M%SZ)"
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
timeout --kill-after=10s 30m python3 -B "$probe/physical.py" run "$out" > "$out/console.log" 2>&1
