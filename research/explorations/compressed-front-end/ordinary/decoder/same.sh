#!/bin/sh
# usage: same.sh NAME [HURT SEED]: every block of every corpus through the decoder of that name and through the shipped one: the way taken, the
# end, the CRC and the bytes. With HURT, that many damaged copies of every block instead. CORPORA: some of them; FILES: these files
# instead, each with its list beside it (`streams`).
top=$(cd "$(dirname "$0")/../../../../.." && pwd); t=$top/target/cfe-ordinary; mkdir -p "$t/out"
name=$1; shift; bad=0; tmp=$t/out/each-$name-$$
one() { # label, file, list, damage
  c=$1; f=$2; l=$3; shift 3
  for x in base "$name"; do "$t/bin/$x-each" "$f" "$l" "$@" > "$tmp-$x" || { echo "$x failed on $c"; exit 1; }; done
  if [ "$name" != base ] && cmp -s "$tmp-base" "$tmp-$name"; then
    echo "$name $c: $(grep -c . "$tmp-base") the same, $(grep -c "refused$" "$tmp-base") of them refused, $(grep -c "refused at" "$tmp-base") by their checksum alone; ways $(sed 's/.* way \([0-9]*\) .*/\1/' "$tmp-base" | sort -n | uniq -c | awk '{printf "%s of %s, ", $1, $2}')"
  else
    echo "$name $c: DIFFERS"; bad=1
    diff "$tmp-base" "$tmp-$name" | head -5
  fi
  rm -f "$tmp-base" "$tmp-$name"
}
if [ -n "$FILES" ]; then
  for f in $FILES; do one "$(basename "$f" .bz2)" "$f" "${f%.bz2}.blocks" "$@"; done
else
  for c in ${CORPORA:-text cargo rustc records random runs pattern onebyte wikidata}; do
    f=$top/corpora/other/$c.bz2; [ "$c" = wikidata ] && f=$top/corpora/wikidata.bz2
    one "$c" "$f" "$t/blocks/$c.blocks" "$@"
  done
fi
exit $bad
