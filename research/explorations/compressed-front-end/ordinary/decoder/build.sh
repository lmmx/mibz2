#!/bin/sh
# usage: build.sh [NAME...]: the decoder's copies, one binary each of `cfe`, `each` and `api` in target/cfe-ordinary/bin. A name is one of `base`
# (shipped), `both` (the question and the fill, as they are kept), `all` (those and the scan for RLE1's runs), or features joined by +.
top=$(cd "$(dirname "$0")/../../../../.." && pwd); t=$top/target/cfe-ordinary; mkdir -p "$t/bin"
[ $# -gt 0 ] || set -- base once count band stop rows fours both all
for x in "$@"; do
  case $x in base) d=base f=;; both) d=changed f=count,band,stop,rows;; all) d=changed f=count,band,stop,rows,fours;; *) d=changed f=$(echo "$x" | tr + ,);; esac
  (cd "$t/$d" && CARGO_TARGET_DIR=$t/build-decoder cargo build --offline --release -j 2 --features "$f" --example cfe --example each --example api 2>&1 | grep -E "^(error|warning: [^\`])|Finished" -A9) || exit 1
  for e in cfe each api; do cp "$t/build-decoder/release/examples/$e" "$t/bin/new-$x-$e" && mv "$t/bin/new-$x-$e" "$t/bin/$x-$e"; done
done
