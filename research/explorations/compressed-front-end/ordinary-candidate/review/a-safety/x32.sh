#!/bin/bash
# x32.sh TREE: the crate for x86_64-unknown-linux-gnux32 by the toolchain at hand; the target's std is fetched into ./x32dl (its own system root)
set -e; cd /home/user/mibz2/target/cfe-text/a-safety; mkdir -p x32dl; cd x32dl; S=/root/.rustup/toolchains/1.99.1-x86_64-unknown-linux-gnu; T=x86_64-unknown-linux-gnux32
[ -d sys ] || { curl -sSf https://static.rust-lang.org/dist/rust-std-1.99.1-$T.tar.xz | tar xJ; mkdir -p sys/lib/rustlib; for f in $S/lib/*; do [ "$(basename "$f")" = rustlib ] || ln -s "$f" sys/lib/; done; ln -s $S/lib/rustlib/x86_64-unknown-linux-gnu sys/lib/rustlib/; ln -s "$PWD/rust-std-1.99.1-$T/rust-std-$T/lib/rustlib/$T" sys/lib/rustlib/; }
R=$PWD/sys; cd "$1"; D=$(mktemp -d -p /home/user/mibz2/target/cfe-text/a-safety)
CARGO_TARGET_DIR=$D RUSTFLAGS="--sysroot $R" nice cargo rustc --lib --crate-type rlib --release --config 'profile.release.lto="off"' --offline --locked --target $T -j 1 2>&1 | grep -A6 "^error\|Finished"; rm -rf "$D"
