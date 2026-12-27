#!/usr/bin/env bash
# oldest.sh TREE CARGO-ARGUMENTS...: a tree by the crate's oldest compiler, in a home of its own (about 0.5 GB; the network once).
# As a first step: RUSTUP_HOME=target/rust180/rustup rustup toolchain install 1.80.0 --profile minimal --no-self-update
# `build --lib` with and without `--release`; tests cannot be built, a development dependency wants a newer edition.
cd /home/user/mibz2; T=$PWD/target/rust180/rustup/toolchains/1.80.0-x86_64-unknown-linux-gnu/bin
export PATH=$T:$PATH RUSTC=$T/rustc RUSTUP_HOME=$PWD/target/rust180/rustup CARGO_HOME=$PWD/target/rust180/cargo CARGO_TARGET_DIR=$PWD/target/rust180/t-$(basename "$1")
mkdir -p "$CARGO_HOME"; cd "$1"; shift; exec nice "$T/cargo" "$@" -j 2 --locked
