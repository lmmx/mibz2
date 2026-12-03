#!/usr/bin/env bash
set -euo pipefail
root=$(git rev-parse --show-toplevel)
cd "$root"
parent="$root/target/a6a-v2-wall-screen"
mkdir -p "$parent"
out="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$out"
exec 3>&1 4>&2
exec > >(tee -a "$out/console.log") 2>&1
logger=$!
finish() {
  rc=$?
  [[ -s "$out/outcome.txt" ]] || echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$out" || rc=1
  exit "$rc"
}
trap finish EXIT
python3 research/composition-probes/a6a-v2-wall-screen/screen.py "$out" "$@"
