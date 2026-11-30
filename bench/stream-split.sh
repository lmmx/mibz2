#!/usr/bin/env bash
# Frozen i9-10900K probe: byte-aligned stream heads as scan-free split points (multistream-head-split).
# Produces one self-contained run directory under target/stream-split/run-<UTC> and packs it
# into one tarball via bench/bundle.sh (compatible with `just submit`).
set -euo pipefail

export RUSTUP_TOOLCHAIN=1.99.1

parent="$PWD/target/stream-split"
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

python3 bench/stream_split.py "$out"
