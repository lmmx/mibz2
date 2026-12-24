#!/usr/bin/env bash
# whole-corpus census in three sequential chunks (each ~95 s single-core); writes out/all233.jsonl
set -euo pipefail
cd "$(dirname "$0")"
rm -f out/all233.jsonl
for k in 0 1 2; do
  OUTFILE=all233 timeout 170 python3 census.py $(cat out/all233.chunk$k.ids) >> out/all233_run.txt 2>&1
done
echo done >> out/all233_run.txt
