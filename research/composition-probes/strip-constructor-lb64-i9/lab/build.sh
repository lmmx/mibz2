#!/usr/bin/env bash
# build.sh WORK SRC NAME LAYOUT KIND: one arm from the source tree SRC into WORK/bin.
# KIND count: `plan` and `finish` outlined and the visitor added. KIND plain: the source as it is.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$1 name=$3-$4-$5
tree=$work/trees/$name
rm -rf "$tree"; mkdir -p "$tree" "$work/bin"
cp -r "$2/." "$tree"; rm -rf "$tree/target" "$tree/.git"
cp "$here/check.rs" "$tree/examples/strip_check.rs"
flags=
[[ $4 == J ]] && flags="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
if [[ $5 == count ]]; then
    cat "$here/visit.rs" >> "$tree/src/placed/contiguous.rs"
    sed -i -e 's/^    fn plan($/    #[inline(never)]\n&/' -e 's/^    fn finish(&self/    #[inline(never)]\n&/' "$tree/src/placed/contiguous.rs"
    [[ $(grep -c '^    #\[inline(never)\]$' "$tree/src/placed/contiguous.rs") -ge 2 ]]
    flags="$flags --cfg strip_visit"
fi
RUSTFLAGS="$flags" cargo build --quiet --release --locked --example strip_check \
    --manifest-path "$tree/Cargo.toml" --target-dir "$work/target/$name"
cp "$work/target/$name/release/examples/strip_check" "$work/bin/$name"
