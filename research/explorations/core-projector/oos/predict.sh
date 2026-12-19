#!/usr/bin/env bash
# Out-of-sample predictions, frozen before reading any timing of the hot-loop sweep.
# usage: predict.sh SCRATCH OUTDIR   (SCRATCH holds the built harnesses and profiles, see README)
set -euo pipefail
sp=$1 out=$2
P=$(cd "$(dirname "$0")/../../../projectors" && pwd)/target/release/projectors
F=$sp/mtf/research/explorations/hot-loop-chain-mtf-front/front-screen/target/release/front-screen
H=$sp/huff/research/explorations/hot-loop-chain-huffman/huff-screen/target/release/hlc-huff-screen
mtf_arms="A:front_screen::a::front_avx2_u8 V0:front_screen::variants::v::front::<0> V1:front_screen::variants::v::front::<1> V3:front_screen::variants::v::front::<4> V3b:front_screen::variants::v::front::<8> V4:front_screen::variants::v::front::<16> V13:front_screen::variants::v::front::<5> V1234:front_screen::variants::v::front::<23>"
huff_arms="A:hlc_huff_screen::drivers::a::run V1:hlc_huff_screen::drivers::v1::run V2:hlc_huff_screen::drivers::v2::run V3:hlc_huff_screen::drivers::v3::run V4:hlc_huff_screen::drivers::v4::run V5:hlc_huff_screen::drivers::v5::run V6:hlc_huff_screen::drivers::v6::run"
for model in "skylake 4" "emeraldrapids 6"; do
  set -- $model
  cpu=$1 disp=$2
  for kern in mtf huff; do
    if [ $kern = mtf ]; then bin=$F arms=$mtf_arms probs=$sp/probs.mtf.txt; else bin=$H arms=$huff_arms probs=$sp/probs.huff.txt; fi
    {
      for a in $arms; do
        name=${a%%:*} sym=${a#*:}
        $P core --cpu $cpu --dispatch $disp --branch-probs $probs --tsv $bin "$sym" | tail -n +2 | sed "s/^/$name\t/"
      done
    } > $out/$kern-$cpu.tsv
    for a in $arms; do
      name=${a%%:*} sym=${a#*:}
      $P core --cpu $cpu --dispatch $disp --branch-probs $probs --quiet-paths $bin "$sym" | sed "s/^/$name: /"
    done > $out/$kern-$cpu.txt
  done
done
