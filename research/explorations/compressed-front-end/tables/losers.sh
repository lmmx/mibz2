#!/bin/sh
# usage: losers.sh [NAME...] : each change of `losers/` made in a copy of this crate, checked and priced on four blocks; `none` for the builder as it is
cd "$(dirname "$0")" || exit
H=$PWD; R=$(cd ../../../../target && pwd); C=$H/../../../../corpora; T=$R/cfe-tables; W=$T/loser
export CARGO_TARGET_DIR=$T/build-loser
for n in ${*:-none levels one-loop halve-32 pointers-16 four-chains sort-by-masks alone-first}; do
  rm -rf "$W"; mkdir -p "$W"; cp -r Cargo.toml Cargo.lock src "$W"
  sed -i "s|path = \"../cfe\"|path = \"$H/../cfe\"|; s|path = \"../../../../target|path = \"$R|" "$W/Cargo.toml"
  [ $n = none ] || (cd "$W" && patch -s -p1 < "$H/losers/$n.patch") || exit
  (cd "$W" && cargo build --release -j 2 --offline --bin check --bin price 2>&1 | grep -E '^error')
  $T/build-loser/release/check 20000 "$C/wikidata.bz2" > /dev/null 2>&1 || echo "$n: WRONG TABLES"
  for l in wikidata-17354504-17723888 wikidata-17723888-17354504 wikidata-44040536-44040848 cargo-54534933-57663000; do
    $R/cfe-sim/release/trace "$T/traces/loser.t" $T/build-loser/release/price wide "$T/traces/$l.lens" 0 0 > /dev/null
    echo "$n $l $($R/cfe-sim/release/sim "$T/traces/loser.t" | awk '$1 == 2 {print $2, $4, $6}')"
  done
done
rm -f "$T/traces/loser.t"
