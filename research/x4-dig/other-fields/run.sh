#!/usr/bin/env bash
# run.sh OUT ITER WORKERS NAME=BIN [NAME=BIN ...]: interleaved processes, ITER iterations; each
# process times 3 rounds of Wikidata x4 (round 0 is warm-up, discarded by score.py). Env vars
# for an arm go in NAME as NAME@VAR=VAL (one).
set -euo pipefail
out=$1; iter=$2; w=$3; shift 3
C=/home/user/mibz2/corpora/wikidata.bz2
: > "$out"
for i in $(seq 1 "$iter"); do
  # rotate the arm order each iteration so no arm always follows the same neighbour
  specs=("$@"); k=$(( (i - 1) % ${#specs[@]} ))
  for spec in "${specs[@]:k}" "${specs[@]:0:k}"; do
    name=${spec%=*}; bin=${spec##*=}
    envset=""; if [[ $name == *@* ]]; then envset=${name#*@}; fi
    env $envset "$bin" "$C" 4 "$w" 3 2>/dev/null | sed "s/^/arm $name iter $i /" >> "$out"
  done
done
