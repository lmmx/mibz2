#!/bin/sh
# build, a short check, prices of blocks 73 and 71
cd "$(dirname "$0")" || exit
export CARGO_TARGET_DIR=$PWD/../../../../target/cfe-tables
cargo build --release -j 2 --offline 2>&1 | grep -E '^(error|warning)|-->|Finished'
timeout 60 $CARGO_TARGET_DIR/release/check 20000 ../../../../corpora/wikidata.bz2 | cut -c1-160 || exit
for b in ${*:-wide lean flip levels}; do echo "$b $(timeout 50 ./run.sh $b | grep '^ *2 ')"; echo "$b $(timeout 50 ./run.sh $b 0 wikidata 17723888 17354504 | grep '^ *2 ')"; done
