#!/bin/sh
# usage: api.sh NAME HURT SEED FILE...: whole files through every public way to decode (`decode`, `decode_parallel`, `decode_whole`, the reader) in the
# decoder of that name and in the shipped one, then HURT damaged copies of each: the same bytes, or the same error at the same place
top=$(cd "$(dirname "$0")/../../../../.." && pwd); t=$top/target/cfe-ordinary; mkdir -p "$t/out"
name=$1; hurt=$2; seed=$3; shift 3; bad=0; tmp=$t/out/api-$name-$$
for f in "$@"; do
  for x in base "$name"; do { "$t/bin/$x-api" "$f" && { [ "$hurt" = 0 ] || "$t/bin/$x-api" "$f" "$hurt" "$seed"; }; } > "$tmp-$x" 2>&1 || { echo "$x failed on $f"; bad=1; }; done
  if cmp -s "$tmp-base" "$tmp-$name"; then echo "$name $(basename "$f"): $(grep -c . "$tmp-base") answers the same, $(grep -c error "$tmp-base") of them errors"
  else echo "$name $(basename "$f"): DIFFERS"; bad=1; diff "$tmp-base" "$tmp-$name" | head -4; fi
  rm -f "$tmp-base" "$tmp-$name"
done
exit $bad
