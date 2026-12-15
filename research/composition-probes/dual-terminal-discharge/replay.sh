#!/usr/bin/env bash
set -euo pipefail
d=$(realpath "$1")
mkdir -p "$d"
for arm in stock flat pop dual scan pack emit; do
    name="$arm"
    if [[ "$name" == dual ]]; then name=d1; fi
    python3 -B stage.py "$d/$name" "$arm" meter
done
python3 run.py "$d" run r1 9 873164 stock flat pop d1
python3 run.py "$d" run r2 9 99102 stock flat pop scan pack
bash audit.sh "$d" stock flat pop dual scan pack emit
python3 -B contrast.py "$d/c1" dual scan pack emit
taskset -c 2 "$d/c1/probe" "$d/../wiki" "$d/../ref" >"$d/c1.log"
python3 report.py "$d/c1.log" dual scan pack emit
for arm in pair tickets literals; do
    python3 -B stage.py "$d/$arm" "$arm" meter
done
python3 run.py "$d" run r3 15 163781 stock flat pop pair tickets literals
for phase in 2 3 4; do
    case "$phase" in
        2) arms=(emit key_emit key_pack key_mask batch) ;;
        3) arms=(key_emit pair single) ;;
        4) arms=(pair tickets literals) ;;
    esac
    python3 -B contrast.py "$d/c$phase" "${arms[@]}"
    taskset -c 2 "$d/c$phase/probe" "$d/../wiki" "$d/../ref" > "$d/c$phase.log"
    python3 report.py "$d/c$phase.log" "${arms[@]}"
done
for arm in pair tickets literals; do
    python3 -B trial.py "$d/test-$arm" "$arm"
done
