#!/bin/bash
set -eu
dir=$1
name=$2
w=$3
x4=$4
raw=$5
last=$6
label=$7
shift 7
order=$(python3 -c 'import random,sys;r=random.Random(600);s=list(range(int(sys.argv[1])+1))
for _ in range(12):
 r.shuffle(s); print("".join(map(str,s)),end="")' "$last")
python3 "$name.py" "$dir/m" meter "$@"
taskset -c 0,1 "$dir/m/test" "$w" "$raw" 2 "$order" >"$label-meter.log" 2>&1
python3 "$name.py" "$dir/t" "$@"
"$dir/t/test" "$x4" "$raw" 4 "$order" >"$label-vm.log" 2>&1
python3 prices.py "$label-vm.log"
