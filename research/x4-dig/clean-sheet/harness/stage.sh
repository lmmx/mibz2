#!/usr/bin/env bash
# stage.sh REV DIR: git archive REV into DIR and add the dig hook + driver (research only).
set -euo pipefail
rev=$1; dir=$2; here=$(cd "$(dirname "$0")" && pwd)
rm -rf "$dir"; mkdir -p "$dir"
git -C "$(git -C "$here" rev-parse --show-toplevel)" archive "$rev" | tar -x -C "$dir"
cat >> "$dir/src/lib.rs" <<'RS'

/// x4-dig research hook: the direct contiguous attempt, without the i9-only admission.
#[doc(hidden)]
pub fn dig_attempt(data: &[u8], workers: usize) -> Option<(Vec<u8>, usize)> {
    placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT)
}
RS
cp "$here/dig.rs" "$dir/examples/dig.rs"
