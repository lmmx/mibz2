#!/bin/bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
D=research/composition-probes/lf-text-anchors
bash "$D/build.sh" "$@"
for tool in "$@"; do
  rustc --edition=2021 --test -O -L dependency=target/release/deps \
    --extern mibz2=target/release/libmibz2.rlib "$D/$tool.rs" -o "target/$tool-tests"
  "target/$tool-tests"
done
