#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path}")
cd research/synthesis/obstruction
g++ -std=c++17 -O3 -mavx2 -mbmi2 -Wall -Wextra -Werror -I"$inc" chain.cpp -o "$w/chain"
"$w/chain" "$w/u" >"$w/first.csv"
bzip2 -9c "$w/u" >"$w/u.coded"
"$w/chain" "$w/u" "$w/u" >"$w/chain.csv" 2>"$w/chain.log"
cmp chain.csv "$w/first.csv"
cmp chain.csv "$w/chain.csv"
cmp chain.log "$w/chain.log"
bzip2 -dc "$w/u.coded" | cmp - "$w/u"
sha256sum "$w/u" "$w/u.coded"
