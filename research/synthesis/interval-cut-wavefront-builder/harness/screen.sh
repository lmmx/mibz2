#!/usr/bin/env bash
# The frozen development screen (README section 4): five processes per arm, three Record
# passes each, arms alternating with `none`. Usage: screen.sh ARM CORPUS OUT.jsonl
set -euo pipefail
arm=$1; corpus=$2; out=$3
bin=$(dirname "$0")/target/release/interval-cut-wavefront-builder
sha=3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf
: > "$out"
for i in 1 2 3 4 5; do
  for a in "$arm" none; do
    "$bin" "$a" "$corpus" 8 3 "$sha" | sed "s/^{/{\"proc\":$i,/" >> "$out"
  done
done
