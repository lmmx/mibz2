#!/usr/bin/env bash
# stage.sh REV DIR [PATCH...]: git archive REV into DIR, add the driver, apply patches
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
rev=$1; dir=$2; shift 2
rm -rf "$dir"; mkdir -p "$dir"
git -C "$(git -C "$here" rev-parse --show-toplevel)" archive "$rev" | tar -x -C "$dir"
mkdir -p "$dir/examples"; cp "$here/driver.rs" "$dir/examples/x4dig.rs"
for p in "$@"; do patch -d "$dir" -p1 < "$p"; done
# the i9's direct route, callable on any host (its admission is i9-topology only)
cat >> "$dir/src/lib.rs" <<'RS'

/// Research only (x4-dig): the direct contiguous attempt `decode_parallel` takes on the i9
#[doc(hidden)]
pub fn dig_direct(data: &[u8], threads: usize) -> Option<Vec<u8>> {
    placed::contiguous::budget::attempt_budget(data, threads, placed::contiguous::MAX_OUTPUT).map(|(o, _)| o)
}
RS
