#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
# A local smoke may use an installed compiler; the real screen enforces 1.99.1 in Python.
if [[ "${1:-}" != --smoke ]]; then export RUSTUP_TOOLCHAIN=1.99.1; fi
parent="$PWD/target/segmented-u24-transfer"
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
timeout --signal=TERM 25m python3 bench/segmented-u24-transfer/screen.py "$out" "$@"
