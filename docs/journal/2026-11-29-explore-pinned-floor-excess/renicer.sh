#!/bin/bash
# renice decoder worker threads (comm mibz2-<digits>) of ab's children to +10; scanner/reader untouched
ab=$1; declare -A done
while kill -0 "$ab" 2>/dev/null; do
  for p in $(cat /proc/$ab/task/*/children 2>/dev/null); do
    for c in /proc/$p/task/*/comm; do
      read -r n < "$c" 2>/dev/null || continue
      if [[ $n =~ ^mibz2-[0-9]+$ ]]; then
        t=${c%/comm}; t=${t##*/}
        [[ -n ${done[$t]} ]] && continue
        renice -n 10 -p "$t" >/dev/null 2>&1 && done[$t]=1
      fi
    done
  done
  sleep 0.003
done
