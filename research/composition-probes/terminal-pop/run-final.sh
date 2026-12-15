#!/bin/bash
# Use libraries staged by prepare.sh and stage.py. All input in RAM as in dec15.
set -euo pipefail
d=$(realpath "$1")
w=$(realpath "$2")
t=$(realpath "$3")
pin=f21715c53427e50547f535328f709e8aa2ce64e9
for f in memory.py score.py; do git show "$pin:research/composition-probes/output-page-domains/$f" > "$d/$f"; done
python3 - "$t" "$d/textref" <<'PY'
import bz2, pathlib, sys
s=pathlib.Path(sys.argv[1]).read_bytes()
q=s[:len(s)//4]
assert s==q*4
pathlib.Path(sys.argv[2]).write_bytes(bz2.decompress(q))
PY
cat "$w" "$w" "$w" "$w" > "$d/x4"
bzip2 -dc "$w" > "$d/ref"
cd "$d/driver"
python3 own.py "$d" "$d/x4" "$d/ref" 4 40 693825 owned+h:42 pair+h:42 w6+h:42 stock+h:0 > "$d/confirm.log"
python3 own.py "$d" "$t" "$d/textref" 4 12 293520 owned+h:42 w6+h:42 > "$d/text.log"
python3 "$d/memory.py" "$d" "$d/x4" "$d/ref" 4 owned+h:42 w6+h:42 pair+h:42 > "$d/mem.log"
for base in owned+h:42 pair+h:42 stock+h:0;do python3 "$d/score.py" "$d/confirm.log" "$base";done
python3 "$d/score.py" "$d/text.log" owned+h:42
