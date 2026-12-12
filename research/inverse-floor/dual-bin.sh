#!/bin/bash
set -eu
cd "$(dirname "$0")"
for f in "$@";do
    opt=(--edition 2021 -O -C target-cpu=skylake --extern mibz2=../../target/dual/libmibz2.rlib)
    rustc "${opt[@]}" "$f.rs" -o "../../target/$f"
    rustc "${opt[@]}" --test "$f.rs" -o "../../target/$f-test"
done
