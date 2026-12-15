#!/usr/bin/env bash
# Frozen physical i9 comparison of the whole-block pool with OSF against the shipped decoder (decoder-composition--pool-osf-vs-shipped): one bundle back.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.99.1}"
parent=target/pool-osf-vs-shipped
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
python3 research/composition-probes/pool-osf-vs-shipped/physical.py run "$dir" "$@"
