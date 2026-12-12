#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch directory}")
cd research/synthesis/markers
for x in local markers fixed single; do
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$x.cpp" -o "$w/check-$x"
    "$w/check-$x" >"$w/$x.log"
    cmp "$x.log" "$w/$x.log"
done
f=$w/mark-u
"$w/check-markers" "$f" 420 10 >"$w/real.csv"
cmp real.csv "$w/real.csv"
bzip2 -9c "$f" >"$f.coded"
"$w/check-markers" "$f" 420 10 read
bzip2 -dc "$f.coded" | cmp - "$f"
echo 'lanes,b,packets,base,jobs,bins,cross,pages,emits,step,raw,r,mark,final,edits,crc' >"$w/fixed-real.csv"
for seed in 712 9999; do
    f=$w/fm-$seed
    "$w/check-fixed" "$f" 328 10 write "$seed" >>"$w/fixed-real.csv"
    bzip2 -9c "$f" >"$f.coded"
    "$w/check-fixed" "$f" 328 10 read "$seed"
    bzip2 -dc "$f.coded" | cmp - "$f"
done
cmp fixed-real.csv "$w/fixed-real.csv"
here=$PWD
(cd "$w"; sha256sum -c "$here/sha256.txt" "$here/fixed-sha256.txt")
echo 'lanes,b,packets,base,jobs,step,tree,raw,r,mark,final,edits,crc' >"$w/single-real.csv"
for seed in 712 9999; do
    f=$w/sg-$seed
    "$w/check-single" "$f" 314 10 write "$seed" >>"$w/single-real.csv"
    bzip2 -9c "$f" >"$f.coded"
    "$w/check-single" "$f" 314 10 read "$seed"
    bzip2 -dc "$f.coded" | cmp - "$f"
done
cmp single-real.csv "$w/single-real.csv"
(cd "$w"; sha256sum -c "$here/single-sha256.txt")
