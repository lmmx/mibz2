#!/usr/bin/env bash
# Interleaved timing: ROUNDS rounds, each running every (build, arm, route) cell once in a fresh
# process with REPS in-process repetitions (rep 0 discarded as cold). Usage: time.sh BINDIR OUT INPUT ROUNDS REPS
set -euo pipefail
bindir=$1 out=$2 input=$3 rounds=${4:-7} reps=${5:-3}
: > "$out"
for r in $(seq 1 "$rounds"); do
  for route in "decode 1" "parallel 4" "reader 4"; do
    for build in def jcc; do
      arms=(base u); [ $((r % 2)) = 0 ] && arms=(u base)
      for arm in "${arms[@]}"; do
        "$bindir/tgt-$arm-$build/release/examples/fill_probe" "$input" $route "$reps" |
          sed "s/^/round=$r build=$build arm=$arm /" >> "$out"
      done
    done
  done
done
