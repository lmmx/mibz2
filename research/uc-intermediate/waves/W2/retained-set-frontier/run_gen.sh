#!/bin/sh
# Exactness witness of the generalised run-only forward constructor on TRAIN (union-of-runs families):
# builds Psi_X from (runs, p, xrun) only, spells T, and compares event/trie/V/piece/word counts with frontier.py.
# usage: ./run_gen.sh [FAMSPEC ...]     default: open sep:,[ hyb:,/w>=8 hyb:,/all  -> out/gen-train.jsonl
cd "$(dirname "$0")"
[ $# -eq 0 ] && set -- open 'sep:,[' 'hyb:,/w>=8' 'hyb:,/all'
EVEN=$(python3 -c "print(' '.join(str(i) for i in range(0,117,2)))")
ODD=$(python3 -c "print(' '.join(str(i) for i in range(1,117,2)))")
for f in "$@"; do
  python3 gen_fwd.py x1 "$f" $EVEN &
  python3 gen_fwd.py x1 "$f" $ODD &
  wait
done >> out/gen-train.jsonl
