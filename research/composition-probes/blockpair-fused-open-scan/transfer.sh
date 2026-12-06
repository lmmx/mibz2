#!/usr/bin/env bash
set -euo pipefail
export RUSTUP_TOOLCHAIN=1.99.1
parent="$PWD/target/column-direct-transfer"
mkdir -p "$parent"
out="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$out"
exec 3>&1 4>&2
exec > >(tee -a "$out/console.log") 2>&1
logger=$!
finish() {
    rc=$?
    if [[ ! -s "$out/outcome.txt" ]]; then
        echo "INCOMPLETE (exit $rc): no verdict" > "$out/outcome.txt"
    fi
    exec 1>&3 2>&4
    wait "$logger" || rc=1
    bash bench/bundle.sh "$out" || rc=1
    exit "$rc"
}
trap finish EXIT
timeout --signal=TERM --kill-after=15s 900s python3 research/composition-probes/blockpair-fused-open-scan/transfer.py "$out"
