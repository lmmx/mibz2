#!/bin/bash
cd /home/user/mibz2/target/cfe-wave3/red
F=/home/user/mibz2/target/cfe-wave3/loop/bin/final; W=/home/user/mibz2/corpora/wikidata.bz2
go() { for t in apart e16x12; do bash trace.sh $1-$t $F $t $W 9 1 $2 $3; done; }
go 73 17354504 17723888
go 97 21962416 22348672
go 53 12061456 12737736
go 93 21180208 21590696
go 269 56300152 57002808
go 171 37802704 38393528
go 385 83237240 83775576
echo done
