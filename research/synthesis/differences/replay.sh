#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=$PWD
work=${1:?scratch path already prepared by diagonal/replay.sh}
test -r "$work/blocks/430.block"
w=$(realpath "$work")
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
cd research/synthesis/differences
python3 -B marked.py >"$w/marked.txt"
cmp marked.txt "$w/marked.txt"
run_case() {
  local exe=$1 src=$2 dir=$3
  shift 3
  g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" "$@" "$src.cpp" -o "$w/check-$exe"
  "$w/check-$exe" "$w/blocks" >"$w/$exe.csv" 2>"$w/$exe.log"
  cmp "$dir/$exe.csv" "$w/$exe.csv"
  if test -f "$dir/$exe.log"; then cmp "$dir/$exe.log" "$w/$exe.log"; fi
  echo "passed $exe"
}
run_case phase ../phase/phase ../phase
run_case geometry geometry .
run_case extreme verify . -DEXTREME
run_case closure closure .
run_case demand demand .
run_case adjacent demand . -DADJACENT
run_case stress stress .
run_case periodic-stress stress . -DPERIODIC
run_case periodic demand . -DPERIODIC
if [[ ${2:-} != quick ]]; then
  # Literal-seeded rescanning can take ten minutes.
  run_case verification verify .
fi
