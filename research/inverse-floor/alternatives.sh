#!/bin/bash
# Join disjoint block changes. No variant or output is committed.
set -euo pipefail
cd "$(dirname "$0")"
workers=${1:-3}
limit=${2:-20}
fixed=${3:-1}
name=${4:-alternatives}
dir=../../target/floor
g++ -std=c++20 -O3 -Wall -Wextra -pedantic reconnect.cpp -o ../../target/reconnect
pids=()
for ((i=0;i<workers;i++)); do
    ../../target/reconnect ../../corpora/wikidata.bz2 "$dir/$name.$i.bz2" "$limit" "$fixed" "$workers" "$i" > "$dir/$name.$i.tsv" 2>"$dir/$name.$i.log" &
    pids+=($!)
done
for p in "${pids[@]}"; do wait "$p";done
python3 -B - "$workers" "$name" <<'PY'
import pathlib,numpy as np,sys
w,name=int(sys.argv[1]),sys.argv[2]
p=pathlib.Path('../../target/floor')
x=np.fromfile('../../corpora/wikidata.bz2',np.uint8)
v=np.zeros_like(x);rows={}
for i in range(w):
    d=np.fromfile(p/f'{name}.{i}.bz2',np.uint8)^x
    assert not np.any(v&d)
    v|=d
    h,*z=(p/f'{name}.{i}.tsv').read_text().splitlines()
    for a in z:
        j=int(a.split('\t')[0]);assert j%w==i and j not in rows
        rows[j]=a
assert len(rows)==233
pathlib.Path(name+'.tsv').write_text('\n'.join([h]+[rows[k] for k in sorted(rows)])+'\n')
(v^x).tofile(p/(name+'.bz2'))
PY
./witnesses.sh "$name"|tee "$name.txt"
