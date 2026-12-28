#!/bin/bash
# From lab, siblings base (clean pin), pin (recipe), bin (empty).
set -eu
arm=$1
d=../vm-$arm
mkdir -p "$d" ../bin
cp -r ../base/{src,Cargo.toml,Cargo.lock,rust-toolchain.toml,examples,README.md,benches,tests} "$d/"
cp ../pin/fp_probe.rs "$d/examples/"
sed -i '
s/let out = mibz2::decode_parallel(.*$/let result = if args.iter().any(|a| a=="--public") { mibz2::decode_parallel(\&data,threads).map(|out|(out,false)) } else { mibz2::placed::contiguous::decode_direct_within(\&data,threads,usize::MAX,usize::MAX) };\n    let (out,fallback) = match result { Ok(x)=>x,Err(e)=>{println!("ERR {e:?}");return} };/
s/    println!($/    println!(/
s/std::mem::forget(out);/if let Ok(path)=env::var("DUMP"){ fs::write(path,\&out).unwrap(); }\n    let start = Instant::now();drop(out);println!("{} {}",fallback,start.elapsed().as_nanos());/
' "$d/examples/fp_probe.rs"
cd "$d"
git init -q
case "$arm" in
base) ;;
lazy) git apply ../pin/lazy-pages.patch ;;
*) git apply ../pin/frames.patch
case "$arm" in
frames) ;;
pools) git apply ../lab/pools.patch ;;
*) git apply ../lab/demand.patch
if [ "$arm" != demand ]; then python3 ../lab/diagnostic.py "$arm"; fi ;;
esac ;;
esac
for layout in default jcc32; do
 export RUSTFLAGS=""
 if [ "$layout" = jcc32 ]; then export RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"; fi
 cargo build -j2 --locked --release --example fp_probe
 cp target/release/examples/fp_probe "../bin/$arm-$layout"
done
