#!/usr/bin/env bash
set -euo pipefail
dir=$(mktemp -d "$1/census.XXXXXXXX")
git -C ../../.. archive d17f767699525122f1343a66b86e751d69531900 src | tar -xC "$dir"
cat census.rs >>"$dir/src/lib.rs"
rustc --edition 2021 -Copt-level=3 --cfg 'feature="out-scratch-flat"' "$dir/src/lib.rs" -o "$dir/count"
"$dir/count" "$1"/{random,records,text,wiki}
