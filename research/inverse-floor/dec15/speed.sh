#!/bin/bash
set -eu
p=$1; x=$2; raw=$3; threads=$4; repeats=$5; seed=$6
shift 6
arms=(stock:0)
pids=()
for arm; do
  python3 speed.py "$p" "$arm" >&2 &
  pids+=($!)
  arms+=("$arm:0")
done
for pid in "${pids[@]}"; do wait "$pid"; done
python3 shoot.py "$p" "$x" "$raw" "$threads" "$repeats" "$seed" "${arms[@]}"
