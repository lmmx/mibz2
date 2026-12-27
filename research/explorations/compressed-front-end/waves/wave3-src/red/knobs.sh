#!/bin/bash
# knobs.sh BLOCK... : both programs under the cycle-stepped core's rules, one line each
cd /home/user/mibz2/target/cfe-wave3/red
while read -r k; do for b in "$@"; do for t in apart e16x12; do
 echo "$b $t [$k] $(nice -n 5 b/release/cyc t/$b-$t.t $k)"
done; done; done <<'K'

pick=1
pick=2
memrs=39
plru=1
l1=6
jcc=1
alias=7
restart=20
wrong=2
wrong=0
rs=60
l2=16
stores=40
oracle=1
flat=1
oracle=1 flat=1
bind=0
rob=160
pick=1 memrs=39 plru=1 l1=6 jcc=1 alias=7 restart=20
K
