#!/bin/bash
# the reviewers' files with a worker's own processor time for the order of turns, and random files of the same kind
cd /home/user/mibz2/target/cfe-text/a-memory/rule; T=../../m/tool-new
export OWN=1 WARM=10; $T clock 2 5 two-*.bz2 refused-two.bz2 wait-*.bz2; $T clock 4 3 four-*.bz2 refused-four.bz2; $T clock 10 3 eight-*.bz2 refused-eight.bz2; unset OWN
for s in 1 2 3; do $T hunt 2 $s 60 2; done; for s in 1 2; do $T hunt 4 $s 40 2; done; $T hunt 10 1 15 2
O=../../m/tool-old; for s in 1 2 3; do $O hunt 2 $s 60 2; done; for s in 1 2; do $O hunt 4 $s 40 2; done; $O hunt 10 1 15 2
echo "-- a grown buffer counted with the old one"; for r in 0 1; do echo "BOTH=$r"; (cd ../found; [ $r = 1 ] && export BOTH=1; ../../m/tool-new files pool 1 *.bz2 | sort -rn | head -4; ../../m/tool-old files pool 1 *.bz2 | sort -rn | head -3); done
