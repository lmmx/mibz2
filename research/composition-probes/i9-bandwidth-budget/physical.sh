#!/usr/bin/env bash
# Frozen i9 sustainable-bandwidth calibration (decoder-composition--i9-bandwidth-budget): one bundle back.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
parent=target/i9-bandwidth-budget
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
git rev-parse HEAD > "$dir/pin.txt"
python3 research/composition-probes/i9-bandwidth-budget/physical.py run "$dir"
