#!/bin/sh
# usage: four.sh: every change to text and binaries in one copy of the decoder, target/cfe-ordinary/four, built as `four` (the question, the fill by
# rows, the run finder and the front of `../windows`) and `three` (without the run finder) into target/cfe-ordinary/bin beside `base`, for
# `same.sh` and `price.sh`. `make.py` and `build.sh base` come first.
set -e
here=$(cd "$(dirname "$0")" && pwd); top=$(cd "$here/../../../../.." && pwd); t=$top/target/cfe-ordinary
rm -rf "$t/four"; python3 -B "$here/../../windows/wire.py" "$t/four" "$t/changed"
for x in three four; do
  f=count,band,stop,rows; [ $x = four ] && f=$f,fours
  (cd "$t/four" && CARGO_TARGET_DIR=$t/build-decoder nice cargo build --offline --release -j 2 --features "$f" --example cfe --example each --example api 2>&1 | grep -E "^(error|warning: [^\`])|Finished" -A9)
  for e in cfe each api; do cp "$t/build-decoder/release/examples/$e" "$t/bin/new-$x-$e" && mv "$t/bin/new-$x-$e" "$t/bin/$x-$e"; done
done
