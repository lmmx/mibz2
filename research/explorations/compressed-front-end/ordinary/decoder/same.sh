#!/bin/sh
# usage: same.sh NAME [HURT SEED]: every block of every corpus through the decoder of that name and through the shipped one: the way taken, the
# end, the CRC and the bytes. With HURT, that many damaged copies of every block instead.
top=$(cd "$(dirname "$0")/../../../../.." && pwd); t=$top/target/cfe-ordinary; mkdir -p "$t/out"
name=$1; shift
for c in ${CORPORA:-text cargo rustc records random runs pattern onebyte wikidata}; do
  file=$top/corpora/other/$c.bz2; [ $c = wikidata ] && file=$top/corpora/wikidata.bz2
  for x in base $name; do "$t/bin/$x-each" "$file" "$t/blocks/$c.blocks" "$@" > "$t/out/each-$x-$c" || exit 1; done
  if cmp -s "$t/out/each-base-$c" "$t/out/each-$name-$c"; then
    echo "$name $c: $(grep -c . "$t/out/each-base-$c") the same, $(grep -c refused "$t/out/each-base-$c") of them refused; ways $(sed 's/.* way \([0-9]*\) .*/\1/' "$t/out/each-base-$c" | sort -n | uniq -c | awk '{printf "%s of %s, ", $1, $2}')"
  else
    echo "$name $c: DIFFERS"
    diff "$t/out/each-base-$c" "$t/out/each-$name-$c" | head -5
  fi
  rm -f "$t/out/each-base-$c" "$t/out/each-$name-$c"
done
