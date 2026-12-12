#!/usr/bin/env bash
set -euo pipefail
w=${1:?scratch}
v=${2:?validation build}
if [[ ! -f $v/libsafe_arch.rlib ]];then (cd ../validation && bash build.sh "$v" "$v/cadence");fi
case " $* " in *" price "*)mkdir -p "$w";python3 price.py generate "$w";;esac
mkdir -p "$w"
cp "$v"/{lap.rs,libmibz2.rlib,libsafe_arch.rlib} ../representatives/{packet,loan}.rs ./*.rs "$w"
cd "$w"
flags=(--edition=2021 -O -C target-cpu=skylake --extern mibz2=libmibz2.rlib --extern safe_arch=libsafe_arch.rlib)
for f in "${@:3}";do
 rustc "${flags[@]}" -C overflow-checks=yes "$f.rs" -o "${f}_verify"
 rustc "${flags[@]}" "$f.rs" -o "$f"
done
