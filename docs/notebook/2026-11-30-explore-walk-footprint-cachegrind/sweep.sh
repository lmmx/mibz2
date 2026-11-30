#!/usr/bin/env bash
# Simulated last-level-cache dose-response of one decode at 1 worker, text and random
# (`ab gen DIR 1`), under cachegrind with D1 = 32 KiB/8-way and LL from 16 MiB to 1 MiB.
# Usage: bash sweep.sh GEN_DIR > llsweep.txt   (run from the repository root, after
# `cargo build --release --example bzcat`); then python3 analyse.py llsweep.txt
set -euo pipefail
gen=$1
for c in text random; do
  for ll in 16777216,16 8388608,16 6291456,12 4194304,16 3145728,12 2097152,16 1048576,16; do
    valgrind --tool=cachegrind --cache-sim=yes --D1=32768,8,64 --LL=$ll,64 \
      --cachegrind-out-file=cgll.out target/release/examples/bzcat 1 2 < "$gen/$c.bz2" > /dev/null 2> /dev/null
    cg_annotate --show=Dr,Dw,DLmr,DLmw cgll.out 2> /dev/null |
      grep -E "room_segments|fill_avx2_trusted|front_avx2|unrle|mtf_avx2|invert_in_place|PROGRAM TOTALS" |
      awk -v c=$c -v ll=$ll '{print c, ll, $0}'
  done
done
rm -f cgll.out
