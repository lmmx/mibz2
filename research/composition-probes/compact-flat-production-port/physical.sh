#!/usr/bin/env bash
# Frozen physical i9 comparison of the compact flat src port in the fully paid pool (decoder-composition--compact-flat-production-port): one bundle back.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.99.1}"
parent=target/compact-flat-production-port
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
python3 research/composition-probes/compact-flat-production-port/physical.py run "$dir" "$@"
