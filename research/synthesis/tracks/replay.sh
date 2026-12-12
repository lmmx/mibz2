#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)/research/synthesis/tracks"
w=$(realpath "${1:?work directory}")
g++ -std=c++17 -O3 -Wall -Wextra -Werror test.cpp -o "$w/test-tracks"
"$w/test-tracks" >"$w/tracks.log"
cmp test.log "$w/tracks.log"
