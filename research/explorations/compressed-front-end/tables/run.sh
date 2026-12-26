#!/bin/sh
# usage: run.sh BUILDER [COLD [FILE BIT BIT]] : trace and price the tables of a block after those of another (Wikidata 73 after 71);
# `run.sh BUILDER 0 hostile`: of over-subscribed sets and one that wants too many cells (`dump hostile`)
cd "$(dirname "$0")" || exit
R=../../../../target
B=$1; C=${2:-0}; F=${3:-wikidata}; X=${4:-17354504}; Y=${5:-17723888}
D=$R/cfe-tables/traces
mkdir -p $D
if [ "$F" = hostile ]; then
  L=$D/hostile.lens; Y=hostile
  [ -f "$L" ] || $R/cfe-tables/release/dump hostile "$L"
else
  L=$D/$(basename "$F")-$X-$Y.lens
  [ -f "$L" ] || $R/cfe-tables/release/dump "../../../../corpora/$F.bz2" "$L" "$X" "$Y"
fi
$R/cfe-sim/release/trace "$D/$B-$C-$Y.t" $R/cfe-tables/release/price "$B" "$L" "$C" 0 > /dev/null
$R/cfe-sim/release/sim "$D/$B-$C-$Y.t"
