#!/bin/bash
cd /home/user/mibz2/target/cfe-wave3/red
while read -r k; do for b in 53 93 97 171 269 385; do for t in apart e16x12; do
 echo "$b $t [$k] $(nice -n 5 b/release/cyc t/$b-$t.t $k)"
done; done; done <<'K'

pick=1
pick=1 memrs=39 plru=1 l1=6 jcc=1 alias=7 restart=20
l3=90
oracle=1
flat=1
K
