#!/bin/bash
W=/tmp/cfe/wave2/codes
export CARGO_TARGET_DIR=$W/target
cd $W/c && cargo build --release --offline -j2 --bin $1 2>&1 | grep -E "^error|^  *--> src/bin/[a-z]*.rs" 
b=$1; f=$2; shift 2
timeout 110 $W/target/release/$b /home/user/mibz2/corpora/$f.bz2 "$@"
