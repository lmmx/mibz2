#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export RUSTUP_TOOLCHAIN=1.99.1
parent="$PWD/target/packed-word-physical-screen-runs"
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
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$out" || rc=1
  exit "$rc"
}
trap finish EXIT
# Includes build/generation/reference work; cap the whole attempt, preserving partial data.
timeout --signal=TERM 20m python3 research/composition-probes/packed-word-physical-screen/screen.py "$out/results" "$@"
