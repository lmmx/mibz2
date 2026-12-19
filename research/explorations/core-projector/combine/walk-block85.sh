#!/usr/bin/env bash
# Combine mode on Open's settled walk, block 85 of the pinned Wikidata file (research/distillate step 1).
# usage: walk-block85.sh BIN PROBS DSTL
#   BIN   distill_dump from the patched worktree at 9a5bb2f5 (research/distillate/README.md, "Reproduce")
#   PROBS branch_profile.py over Callgrind of `BIN one85.bz2 - one` (block 85 alone, `BIN FILE one85.bz2 extract 85`)
#   DSTL  block85.dstl from `distillate walk`
# Core cycles per stage are each function's profiled loop cycles (tsv column loop_cycles, a total over all calls).
set -euo pipefail
bin=$1 probs=$2 dstl=$3
P=$(cd "$(dirname "$0")/../../../projectors" && pwd)/target/release/projectors
declare -A stage=(
  ['<mibz2::open::out_tail_tour::Arena>::run_out_u16_v2_fast']=chase
  ['<mibz2::open::out_tail_tour::Arena>::chase_pages']=chase
  ['<mibz2::open::out_tail_tour::Arena>::spell_direct_settle::<true>']=spell
  ['mibz2::open::out_tail_tour::spell_evac_u16_settle::<true>']=spell
  ['<mibz2::open::out_tail_tour::PageSettlement<true>>::settle']=settle
  ['mibz2::crc::clmul_update_clean_rle1_avx2']=settle
  ['<mibz2::open::out_tail_tour::Arena>::evacuate_to_edges_u16']=evac
)
for model in "skylake 4" "emeraldrapids 6"; do
  set -- $model
  declare -A cyc=([chase]=0 [spell]=0 [settle]=0 [evac]=0)
  for f in "${!stage[@]}"; do
    c=$($P core --cpu $1 --dispatch $2 --branch-probs "$probs" --tsv "$bin" "$f" | tail -n +2 | awk -F'\t' '{s+=$23} END{printf "%.0f", s}')
    cyc[${stage[$f]}]=$(( ${cyc[${stage[$f]}]} + c ))
  done
  all=$(( ${cyc[chase]} + ${cyc[spell]} + ${cyc[settle]} + ${cyc[evac]} ))
  echo "### core model $1 (dispatch $2)"
  $P combine --machine vm --passes 2 --core all=$all:1 --core chase=${cyc[chase]}:1 --core spell=${cyc[spell]}:1 --core settle=${cyc[settle]}:1 --core evac=${cyc[evac]}:1 "$dstl"
done
