#!/usr/bin/env bash
# Frozen i9 phase-table benchmark for T97 (decoder-composition--shipped-parallel-phase-table):
# full shipped 10-thread parallel decoder phase table on Wikidata x4 plus diagnostic forced-kernel
# comparisons of #2946 and #2953 only on routes they actually change. Diagnostic only.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.99.1}"
parent=target/shipped-parallel-phase-table
mkdir -p "$parent"
dir="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$dir"
exec 3>&1 4>&2
exec > >(tee -a "$dir/console.log") 2>&1
logger=$!
finish() {
  rc=$?
  [[ -s "$dir/outcome.txt" ]] || echo "INCOMPLETE (exit $rc)" > "$dir/outcome.txt"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$dir" || rc=1
  exit "$rc"
}
trap finish EXIT
python3 research/composition-probes/shipped-parallel-phase-table/physical.py run "$dir" "$@"
