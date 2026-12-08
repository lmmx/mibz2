#!/usr/bin/env bash
# The frozen development screen (README section 4): 9 pairs of processes, alternating AB and BA,
# 3 reps each, then the shipped context. Usage: screen.sh CORPUS OUT.jsonl
set -euo pipefail
corpus=$1; out=$2
bin=$(dirname "$0")/target/release/fused-interval-cut
sha=3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf
: > "$out"
for i in 1 2 3 4 5 6 7 8 9; do
  if [ $((i % 2)) -eq 1 ]; then order="open fused"; else order="fused open"; fi
  for arm in $order; do
    "$bin" "$arm" "$corpus" 8 3 "$sha" | sed "s/^{/{\"pair\":$i,/" >> "$out"
  done
done
for i in 1 2 3; do
  "$bin" shipped "$corpus" 8 3 "$sha" | sed "s/^{/{\"pair\":0,\"ctx\":$i,/" >> "$out"
done
