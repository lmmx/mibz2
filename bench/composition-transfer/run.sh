#!/usr/bin/env bash
# Frozen i9-10900K screen: physical wall-time transfer of the #2391 and #2392 decoder compositions
# (docs/journal/2026-12-03-composition-transfer/registration.md). One new run directory under
# target/composition-transfer/run-<UTC>, packed by bench/bundle.sh (compatible with `just submit`).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export RUSTUP_TOOLCHAIN=1.99.1

parent="$PWD/target/composition-transfer"
mkdir -p "$parent"
out="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$out"

exec 3>&1 4>&2
exec > >(tee -a "$out/console.log") 2>&1
logger=$!

finish() {
  rc=$?
  if [[ ! -s "$out/outcome.txt" ]]; then
    echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"
  fi
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$out" || rc=1
  exit "$rc"
}
trap finish EXIT

python3 bench/composition-transfer/screen.py "$out" "$@"
