#!/bin/bash
# whole.sh HURT SEED FILES..: every public way to decode, each buffer between closed pages, ours against stock's answers
cd /home/user/mibz2/target/cfe-text/a-safety; h=$1; s=$2; shift 2
nice bin/stock $h $s "$@" > w-stock.txt 2>w-stock.err || { echo "stock ended $?"; tail -3 w-stock.err; }
for v in "ENDS=0 FILL=1 bin/ours" "ENDS=1 FILL=255 bin/ours" "ENDS=0 FILL=255 bin/ours-chk"; do
 env ${v% *} nice ${v##* } $h $s "$@" > w-ours.txt 2>w-ours.err; e=$?
 echo "$v: exit $e, $(wc -l < w-ours.txt) lines, $(cmp w-stock.txt w-ours.txt && echo same || echo DIFFERENT), $(grep -c panicked w-ours.err) panics"; done
