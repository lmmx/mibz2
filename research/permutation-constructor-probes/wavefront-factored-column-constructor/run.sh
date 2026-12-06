#!/usr/bin/env bash
# Decisive i9 run for registration.md (frozen at 94485428); one attempt, 20-minute cap.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export RUSTUP_TOOLCHAIN=1.99.1
parent="$PWD/target/wavefront-column-runs"
mkdir -p "$parent"
out="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$out"
exec 3>&1 4>&2
exec > >(tee -a "$out/console.log") 2>&1
logger=$!
finish() {
  rc=$?
  if [[ -s "$out/results/outcome.txt" ]]; then
    cp "$out/results/outcome.txt" "$out/outcome.txt"
  else
    echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"
  fi
  [[ -s "$out/results/commits.txt" ]] && cp "$out/results/commits.txt" "$out/commits.txt"
  [[ -s "$out/results/inputs.txt" ]] && cp "$out/results/inputs.txt" "$out/inputs.txt"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$out" || rc=1
  exit "$rc"
}
trap finish EXIT
timeout --signal=TERM 20m python3 research/permutation-constructor-probes/wavefront-factored-column-constructor/physical.py "$out/results" "$@"
