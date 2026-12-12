#!/bin/bash
set -eu
cd "$(dirname "$0")"/../..
cargo build --release --locked --lib
for file in "$@"; do
  rustc --edition 2021 -O -C target-cpu=skylake -L dependency=target/release/deps \
   --extern mibz2=target/release/libmibz2.rlib research/inverse-floor/"$file".rs -o target/"$file"
done
