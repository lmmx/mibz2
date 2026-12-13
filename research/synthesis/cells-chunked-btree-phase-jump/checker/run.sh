#!/bin/sh
# Reproduce all data/ artefacts for cells-chunked-btree-phase-jump.
# Usage: sh run.sh WINDOWS_DIR WORK_DIR
#   WINDOWS_DIR: bench-data:windows/wikidata-20261019 (containing w00.bin..w11.bin & wikidata.json)
#   WORK_DIR:    scratch directory outside the repository
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
data="$here/../data"
work="$2"
mkdir -p "$work" "$data"

if [ ! -d "$work/cols/heldout" ] || [ ! -d "$work/cols/train" ]; then
  python3 -I "$root/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py" "$1" "$work/blocks"
  c++ -O2 -std=c++17 "$root/research/synthesis/interval-cut-position-census/checker/prep.cpp" -o "$work/prep"
  "$work/prep" "$work/cols" $(ls "$work"/blocks/*.block | sort)
fi

RUSTUP_AUTO_INSTALL=0 rustc --edition 2021 -O -C debug-assertions=on "$here/phase_jump.rs" -o "$work/phase_jump_dbg"
RUSTUP_AUTO_INSTALL=0 rustc --edition 2021 -O "$here/phase_jump.rs" -o "$work/phase_jump"

"$work/phase_jump_dbg" selftest > "$data/selftest.txt"
"$work/phase_jump" adversarial > "$data/adversarial.tsv"

# 233 real Wikidata blocks (117 train + 116 held-out)
run_both() {
  mode="$1"
  out="$2"
  "$work/phase_jump" census "$work/cols" train 117 "$mode" > "$out"
  "$work/phase_jump" census "$work/cols" heldout 116 "$mode" | tail -n +2 >> "$out"
}

run_both elementary "$data/wikidata-elementary.tsv"
run_both b16_mt "$data/wikidata-b16-mt.tsv" &
pid1=$!
run_both b16_ms "$data/wikidata-b16-ms.tsv" &
pid2=$!
wait "$pid1" "$pid2"

run_both treap_mt "$data/wikidata-treap-mt.tsv" &
pid1=$!
"$work/phase_jump" census "$work/cols" heldout 116 b4_mt > "$data/heldout-b4-mt.tsv" &
pid2=$!
wait "$pid1" "$pid2"

"$work/phase_jump" census "$work/cols" heldout 116 b8_mt > "$data/heldout-b8-mt.tsv" &
pid1=$!
"$work/phase_jump" census "$work/cols" heldout 116 b32_mt > "$data/heldout-b32-mt.tsv" &
pid2=$!
wait "$pid1" "$pid2"

"$work/phase_jump" census "$work/cols" heldout 116 b64_mt > "$data/heldout-b64-mt.tsv"

python3 -I "$here/summarise.py" "$data" > "$data/summary.txt"
cd "$data" && sha256sum selftest.txt adversarial.tsv wikidata-elementary.tsv wikidata-b16-mt.tsv wikidata-b16-ms.tsv wikidata-treap-mt.tsv heldout-b4-mt.tsv heldout-b8-mt.tsv heldout-b32-mt.tsv heldout-b64-mt.tsv summary.txt > SHA256SUMS
