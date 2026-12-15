#!/bin/bash
set -eu
d=$1; w=$2; shift 2
python3 probe.py "$d" "$@"
taskset -c 2 "$d/probe" "$w" 12 > "$d/results.log" 2>"$d/census.txt"
python3 stats.py "$d/results.log"
