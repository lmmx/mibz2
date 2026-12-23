#!/usr/bin/env bash
# stage.sh REV OUT: REV's tree in OUT/src with the measurement entry, built in OUT/target.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
rev=$1 out=$2
mkdir -p "$out/src"
top=$(git -C "$here" rev-parse --show-toplevel)
git -C "$top" archive "$rev" | tar -x -C "$out/src"
cat "$here/entry.rs" >> "$out/src/src/placed/contiguous/budget.rs"
sed -i 's/^pub(crate) mod budget;/pub mod budget;/' "$out/src/src/placed/contiguous.rs"
cp "$here/one_call.rs" "$out/src/examples/one_call.rs"
cd "$out/src" && cargo build -q --locked --release --target-dir "$out/target" --example one_call
sha256sum "$out/target/release/examples/one_call"
