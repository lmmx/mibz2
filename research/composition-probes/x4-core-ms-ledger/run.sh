#!/usr/bin/env bash
# One complete paired VM run under the host-local heavy lock: interleaved processes of
# the instrumented qbase (L), the same with whole-destination huge-page advice (H), the same with every destination page provisioned before the
# timed epoch (P, an oracle), and the timer-free build (O). Raw output to $OUT.
# usage: run.sh BUILD_DIR BUILD_OFF_DIR OUT [CYCLES] [WORKERS]
set -euo pipefail
b=$1/release/examples/ledger
o=$2/release/examples/ledger
out=$3
cycles=${4:-6}
workers=${5:-4}
corpus=corpora/wikidata.bz2
exec 9>/tmp/mibz2-heavy.lock
flock 9
{
  echo "# $(date -u +%FT%TZ) $(nproc) cpus; $(grep -m1 'model name' /proc/cpuinfo)"
  echo "# L $(sha256sum "$b" | cut -c1-16)  O $(sha256sum "$o" | cut -c1-16)  corpus $(sha256sum $corpus | cut -c1-16)"
  for c in $(seq 1 "$cycles"); do
    order="L H P O"
    (( c % 2 == 0 )) && order="O P H L"
    for arm in $order; do
      case $arm in
        L) echo "== cycle $c arm L"; "$b" $corpus 4 "$workers" 3 ;;
        H) echo "== cycle $c arm H"; LEDGER_THP=1 "$b" $corpus 4 "$workers" 3 ;;
        P) echo "== cycle $c arm P"; LEDGER_PREFAULT=1 "$b" $corpus 4 "$workers" 3 ;;
        O) echo "== cycle $c arm O"; "$o" $corpus 4 "$workers" 3 ;;
      esac
    done
  done
} > "$out" 2>&1
