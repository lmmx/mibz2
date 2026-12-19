#!/usr/bin/env bash
# Retrospective: the core projector on the elimination-chain screen (branch research/elimination-chain).
# usage: retro.sh SCREEN_BIN PROBS OUTDIR
#   SCREEN_BIN  elim-screen/target/release/icr3-elim-screen built on research/elimination-chain
#   PROBS       tools/branch_profile.py over Callgrind of `SCREEN_BIN elim.dump 1 ARM` (profiles/probs.elim.txt)
set -euo pipefail
E=$1 probs=$2 out=$3
P=$(cd "$(dirname "$0")/../../../projectors" && pwd)/target/release/projectors
arms="A:<icr3_elim_screen::a::Elim>::eliminate B:<icr3_elim_screen::b::Elim>::eliminate V1:<icr3_elim_screen::v::Elim>::eliminate_v1 V3:<icr3_elim_screen::v::Elim>::eliminate_v3 V6:<icr3_elim_screen::v::Elim>::eliminate_v6"
for a in $arms; do
  name=${a%%:*} sym=${a#*:}
  $P core --branch-probs "$probs" --tsv "$E" "$sym" | tail -n +2 | sed "s/^/$name\t/"
done > "$out/retro.tsv"
for a in $arms; do
  name=${a%%:*} sym=${a#*:}
  echo "#### $name"
  $P core --branch-probs "$probs" --quiet-paths "$E" "$sym"
  echo "#### $name, static (no profile)"
  $P core --quiet-paths "$E" "$sym" | grep -E '^function|estimate|bottleneck'
  echo "#### $name, store-forwarding penalty 0"
  $P core --branch-probs "$probs" --stlf-penalty 0 --quiet-paths "$E" "$sym" | grep -E 'estimate'
done > "$out/retro.txt"
