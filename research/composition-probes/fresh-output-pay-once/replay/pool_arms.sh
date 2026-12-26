#!/bin/bash
# pool_arms.sh DIR < arms > results: each input line is `name VAR=x ...`; three at a time, output in input order.
D=$1; t=$(mktemp -d); n=0
while read -r name rest; do n=$((n+1)); printf '%s\t%s\t%s\n' "$(printf %03d $n)" "$name" "$rest"; done > $t/list
xargs -P3 -d'\n' -I{} bash -c 'IFS=$'"'\\t'"' read -r i name rest <<< "$1"; printf "%-26s %s\n" "$name" "$(env $rest "$2/pool" "$2/blocks.u32" "$2/blocks.idx")" > "$3/$i.out"' _ {} "$D" $t < $t/list
cat $t/*.out; rm -r "$t"
