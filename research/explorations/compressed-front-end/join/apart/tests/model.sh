#!/usr/bin/env bash
# model.sh TREE [--more]: builds model.rs with TREE's own claiming rule and runs it. --more: larger files and four workers
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd) tree=$(cd "$1" && pwd); shift
out=$here/../../../../../../target/cfe-apart/model; mkdir -p "$out"
cp "$here/model.rs" "$out/model.rs"; cp "$tree/src/placed/contiguous/claim.rs" "$out/claim.rs"
rustc --edition 2021 -O -o "$out/model" "$out/model.rs"
nice "$out/model" "$@"
