#!/bin/sh
# usage: build.sh [NAME...]: the decoder's copies, one binary each of `cfe` and `each` in target/cfe-ordinary/bin
top=$(cd "$(dirname "$0")/../../../../.." && pwd); t=$top/target/cfe-ordinary; mkdir -p "$t/bin"
[ $# -gt 0 ] || set -- base once bound count band rows both
for x in "$@"; do
  case $x in base) d=base f=;; both) d=changed f=count,rows;; *) d=changed f=$x;; esac
  (cd "$t/$d" && CARGO_TARGET_DIR=$t/build-decoder cargo build --offline --release -j 2 --features "$f" --example cfe --example each 2>&1 | grep -E "^error|Finished" -A9) || exit 1
  for e in cfe each; do cp "$t/build-decoder/release/examples/$e" "$t/bin/new-$x-$e" && mv "$t/bin/new-$x-$e" "$t/bin/$x-$e"; done
done
