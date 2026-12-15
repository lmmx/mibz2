#!/bin/bash
# Fixed confirmation. Keep logs outside the source tree.
set -euo pipefail
d=$(realpath "$1")
x=$(realpath "$2")
raw=$(realpath "$3")
text=$(realpath "$4")
guard=$(realpath "$5")
here=$(pwd)
cd "$d/driver"
arms=(owned:42 owned+h:42 stock:0 vextent:3042 vextent+h:3042)
python3 own.py "$d" "$x" "$raw" 4 40 905713 "${arms[@]}" > "$d/confirm.log"
python3 own.py "$d" "$text" "$guard" 4 12 562943 owned:42 vextent:3042 > "$d/text.log"
python3 "$here/memory.py" "$d" "$x" "$raw" 4 owned:42 vextent:3042 > "$d/mem.log"
