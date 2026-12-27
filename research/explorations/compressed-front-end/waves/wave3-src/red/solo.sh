#!/bin/bash
# the first core on every traced block
cd /home/user/mibz2/target/cfe-wave3/red
for b in 73 53 93 97 171 269 385; do for t in apart e16x12; do for k in "" "jcc=1" "l1=6" "plru=1" "alias=7" "rs=60" "jcc=1 l1=6"; do
 echo "$b $t [$k] $(nice -n 5 b/release/sim t/$b-$t.t $k | awk '/^ *[0-9]+ +[0-9]+/ && $1<100 {c+=$2;s+=$4;m+=$6;l+=$7;w=w sprintf(" %d:%.1f",$1,$2/1000)} END{printf "%.1f k cycles %.1f k slots %d misp %d l1 |%s",c/1000,s/1000,m,l,w}')"
done; done; done
