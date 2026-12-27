#!/bin/bash
# price13.sh PROGRAM TURN... : means over the 13 blocks of kern/README.md, after two warming blocks
D=/home/user/mibz2/target/cfe-wave3/loop; W=/home/user/mibz2/corpora/wikidata.bz2; B=$1; shift
for t in "$@"; do $D/price.sh $B $t $W 9 2 16934400 17354504 $(cat $D/b13) | awk '{ sub(/\|.*/, ""); $2 /= 13; $5 /= 13; $8 /= 13; $10 /= 13; $12 /= 13; print "mean of 13:", $0 }'; done
