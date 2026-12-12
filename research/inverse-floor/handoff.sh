#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic handoff.cpp -o "$d/handoff"
python3 - <<'PY' | "$d/handoff" >handoff.tsv
import csv
for name in ['room','carrier']:
 a=list(csv.DictReader(open(name+'.tsv'),delimiter='\t'))
 assert len(a)==431
 for x in a*4:print(x['work'],x['decoded'])
PY
