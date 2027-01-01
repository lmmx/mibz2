#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
for suite in primary parallel high breadth mix limit; do
  echo "Begin $suite $(date -u)"
  python3 screen.py "$1" "$2/$suite.csv" "$suite" 2>"$2/$suite.err"
  python3 score.py "$2/$suite.csv" > "$2/$suite.txt"
done
