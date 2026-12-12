#!/usr/bin/env bash
set -euo pipefail
d=$(git rev-parse --show-toplevel)/research/synthesis
mkdir -p "$5"
cd "$5"
python3 "$d/letter_queue/run.py" "$1" "$2" "$3" "$4"
python3 "$d/letter_queue/score.py" prices.csv|tee paired.txt
