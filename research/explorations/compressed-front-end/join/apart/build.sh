#!/usr/bin/env bash
# build.sh STOCK JOIN APART: the programs for ten.sh, into target/cfe-apart/bin/{S,J,A}: `bytes` (for memory; not run, see README.md) from each tree as
# it is, `waits` from a copy that counts waiting plans (waits.py). Default release profile, no flags.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd) top=$(cd "$(dirname "$0")/../../../../.." && pwd)
work=$top/target/cfe-apart
i=0
for arm in S J A; do
    tree=$(cd "$1" && pwd); shift
    mkdir -p "$work/bin/$arm"
    for kind in waits bytes; do
        copy=$work/copies/$arm-$kind
        python3 -B "$here/waits.py" "$tree" "$copy"
        [[ $kind == waits ]] || cp "$tree/src/placed/contiguous.rs" "$copy/src/placed/contiguous.rs"
        cp "$here/../meter/rust/meter_bytes.rs" "$copy/examples/"
        grep -q '^\[workspace\]' "$copy/Cargo.toml" || printf '\n[workspace]\n' >> "$copy/Cargo.toml"
        [[ -e $work/bin/$arm/$kind && $work/bin/$arm/$kind -nt $tree/src/placed/contiguous.rs ]] && continue
        nice cargo build --quiet --release --locked --offline -j 2 --example meter_bytes --manifest-path "$copy/Cargo.toml" --target-dir "$work/build/$arm-$kind"
        cp "$work/build/$arm-$kind/release/examples/meter_bytes" "$work/bin/$arm/$kind"
        echo "$arm $kind"
    done
done
