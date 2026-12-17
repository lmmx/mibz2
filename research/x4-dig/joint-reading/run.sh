#!/usr/bin/env bash
# Paired, interleaved oracle-ceiling run: for each cycle, every (build, arm) process in an
# order that reverses on even cycles. Raw lines to $OUT.
# usage: run.sh OUT CYCLES WORKERS ARMS... (builds from $BUILDS, "name=path" pairs)
set -euo pipefail
out=$1; cycles=$2; workers=$3; shift 3
arms="$*"
corpus=corpora/wikidata.bz2
{
  echo "# $(date -u +%FT%TZ) $(nproc) cpus; $(grep -m1 'model name' /proc/cpuinfo); corpus $(sha256sum $corpus | cut -c1-16)"
  for b in $BUILDS; do echo "# build ${b%%=*} $(sha256sum ${b#*=} | cut -c1-16)"; done
  for c in $(seq 1 "$cycles"); do
    list=""
    for b in $BUILDS; do for a in $arms; do list="$list $b:$a"; done; done
    (( c % 2 == 0 )) && list=$(echo $list | tr ' ' '\n' | tac | tr '\n' ' ')
    for item in $list; do
      b=${item%%:*}; a=${item##*:}
      "${b#*=}" $corpus 4 "$workers" "${ROUNDS:-3}" "$a" 2>/dev/null | sed "s/^/cycle $c build ${b%%=*} /"
    done
  done
} > "$out"
