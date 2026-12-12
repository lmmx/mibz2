#!/usr/bin/env bash
set -euo pipefail
d=$PWD
w=${1:?absolute scratch}
c=${2:?built cadence directory}
mkdir -p "$w"
if test ! -f "$c/libmibz2.rlib"; then (cd ../cadence && bash build.sh "$c");fi
cp "$c"/{cursor.rs,tape.rs,lap.rs,libmibz2.rlib} "$d"/../cadence/{loan.rs,bench.rs,ribbon.rs,schedule.rs} cells.rs test.rs "$w"
cd "$w"
: "${CARGO_HOME:=$HOME/.cargo}"
p=$(echo "$CARGO_HOME"/registry/cache/*/safe_arch-1.2.0.crate)
if test ! -f "$p"; then
    cargo info safe_arch@1.2.0 >/dev/null
    p=$(echo "$CARGO_HOME"/registry/cache/*/safe_arch-1.2.0.crate)
fi
test "$(sha256sum "$p"|cut -d ' ' -f1)" = 42c6efa15875e6ecb39ca61fb0b0c1a40b84fac5a5ffe71eef7d1000c8eb3f5f
tar -xzf "$p"
rustc --edition=2024 --crate-name=safe_arch --crate-type=rlib -C target-cpu=skylake -O safe_arch-1.2.0/src/lib.rs -o libsafe_arch.rlib
python3 "$d/prepare.py"
flags=(--edition=2021 -O -C target-cpu=skylake --extern mibz2=libmibz2.rlib --extern safe_arch=libsafe_arch.rlib)
rustc "${flags[@]}" -C overflow-checks=true test.rs -o test
./test
rustc "${flags[@]}" bench.rs -o bench
