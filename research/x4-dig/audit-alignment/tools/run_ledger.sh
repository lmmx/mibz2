#!/usr/bin/env bash
# Interleaved x4-core-ms-ledger run, default vs JCC-32B builds of the same instrumented qbase.
# Arms: D = default L, J = JCC-32B L, E = default + LEDGER_THP (whole-destination MADV_HUGEPAGE),
#       K = JCC-32B + LEDGER_THP. Output parsed by research/composition-probes/x4-core-ms-ledger/score.py
# usage: run_ledger.sh DEF_BIN JCC_BIN CORPUS OUT CYCLES WORKERS
set -euo pipefail
d=$1; j=$2; corpus=$3; out=$4; cycles=$5; workers=$6
{
  echo "# $(date -u +%FT%TZ) $(nproc) cpus; $(grep -m1 'model name' /proc/cpuinfo)"
  echo "# D $(sha256sum "$d" | cut -c1-16)  J $(sha256sum "$j" | cut -c1-16)  corpus $(sha256sum "$corpus" | cut -c1-16)"
  for c in $(seq 1 "$cycles"); do
    order="D J E K"; (( c % 2 == 0 )) && order="K E J D"
    for arm in $order; do
      echo "== cycle $c arm $arm"
      case $arm in
        D) "$d" "$corpus" 4 "$workers" 3 ;;
        J) "$j" "$corpus" 4 "$workers" 3 ;;
        E) LEDGER_THP=1 "$d" "$corpus" 4 "$workers" 3 ;;
        K) LEDGER_THP=1 "$j" "$corpus" 4 "$workers" 3 ;;
      esac
    done
  done
} > "$out" 2>&1
