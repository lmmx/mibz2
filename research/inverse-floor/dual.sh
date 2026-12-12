#!/bin/bash
set -eu
cd "$(dirname "$0")"/../..
# Leave the earlier build intact. Only this disposable copy exposes bands.
s=target/dual
mkdir -p "$s"
cp -R src "$s/"
echo "pub fn scan_counts(x:&[u8],runs:&mut Vec<(u32,u8,u8)>,k:Kernels)->Result<(),ErrorKind>{find_runs(x,runs,k)}" >>"$s/src/rle.rs"
echo "pub use rle::scan_counts;" >>"$s/src/lib.rs"
r=research/inverse-floor
cat "$r"/{view.rs,bands.rs} >>"$s"/src/open.rs
if [ -f "$r"/reverse.rs ];then cat "$r"/reverse.rs >>"$s"/src/open.rs;fi
echo "pub use open::{Supply,View};" >>"$s"/src/lib.rs
python3 "$r/dual-source.py"
rustc --edition 2021 -O --crate-type rlib --crate-name mibz2 "$s"/src/lib.rs -o "$s"/libmibz2.rlib
for file in "$@";do
    flags=(--edition 2021 -O -C target-cpu=skylake --extern mibz2="$s"/libmibz2.rlib)
    rustc "${flags[@]}" "$r/$file.rs" -o "target/$file"
    rustc "${flags[@]}" --test "$r/$file.rs" -o "target/$file-test"
done
