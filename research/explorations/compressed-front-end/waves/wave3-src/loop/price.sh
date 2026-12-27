#!/bin/bash
# price.sh PROGRAM TURN FILE LEVEL WARM BIT... : the regions, thousands of cycles and slots
export VALGRIND_OPTS=--vex-guest-chase=no
S=/home/user/mibz2/target/cfe-sim/release; D=/home/user/mibz2/target/cfe-wave3/loop; T=$D/tr/$$.t
nice $S/trace $T "$@" >/dev/null 2>$T.err || cat $T.err
for sim in "${SIM:-}"; do
nice $S/sim $T $sim > $T.out
awk -v n="$2 $SIM" '/^ *[0-9]+ +[0-9]+ +[0-9]+ +[0-9]+ / && $1 < 100 { r[$1] = $0; c += $2; i += $3; s += $4; m += $6; l += $7; l2 += $8; for (k = 11; k <= 15; k++) { gsub(/[\[\],]/, "", $k); st[k] += $k } w = w sprintf(" %d:%.1f/%.0f/%d/%d", $1, $2/1000, $4/1000, $6, $7) }
  END { printf "%-22s %7.1f k cycles %7.1f k slots %5d misp %6d l1 %5d l2 | stalls k: deliver %.0f restart %.0f rob %.0f rs %.0f buf %.0f |%s\n", n, c/1000, s/1000, m, l, l2, st[11]/1000, st[12]/1000, st[13]/1000, st[14]/1000, st[15]/1000, w }' $T.out
done
[ -n "$KEEP" ] && mv $T $D/tr/$KEEP.t || rm -f $T
rm -f $T.err $T.out
