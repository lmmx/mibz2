#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch directory}")
cd research/synthesis/ranks
for x in verify lift radix; do
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$x.cpp" -o "$w/ranks-$x"
    arg=()
    case "$x" in
        verify) file=ranks-u; run=tiny;;
        lift) file=lift-u; run=lift; arg=(50);;
        radix) file=rad-u; run=radix; arg=(195);;
    esac
    "$w/ranks-$x" >"$w/$run.log"
    cmp "$run.log" "$w/$run.log"
    path=$w/$file
    "$w/ranks-$x" "$path" "${arg[@]}"
    bzip2 -9c "$path" >"$path.coded"
    "$w/ranks-$x" "$path" "${arg[@]}" read
    bzip2 -dc "$path.coded" | cmp - "$path"
done
here=$PWD
(cd "$w"; sha256sum -c "$here/sha256.txt")
