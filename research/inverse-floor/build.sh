#!/bin/bash
set -eu
cd "$(dirname "$0")"/../..
# Expose the existing private in-place finish and count recognizer and a borrowed view of Open in a scratch copy.
mkdir -p target/floor
cp -R src target/floor/
echo "pub fn scan_counts(x:&[u8],runs:&mut Vec<(u32,u8,u8)>,k:Kernels)->Result<(),ErrorKind>{find_runs(x,runs,k)}" >>target/floor/src/rle.rs
echo "pub use rle::scan_counts;" >>target/floor/src/lib.rs
echo 'pub fn finish_lap(v:&mut Vec<u8>,r:&mut Vec<(u32,u8,u8)>,s:&mut Vec<u8>,k:Kernels)->Result<u32,ErrorKind>{ rle::unrle_in_place(v,r,s,k) }' >>target/floor/src/lib.rs
cat research/inverse-floor/view.rs >>target/floor/src/open.rs
echo "pub use open::{Supply,View};" >>target/floor/src/lib.rs
rustc --edition 2021 -O --crate-type rlib --crate-name mibz2 target/floor/src/lib.rs -o target/floor/libmibz2.rlib
for file in "$@"; do
  rustc --edition 2021 -O -C target-cpu=skylake \
   --extern mibz2=target/floor/libmibz2.rlib research/inverse-floor/"$file".rs -o target/"$file"
done
