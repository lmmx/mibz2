#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?scratch};d=${2:?fixtures}
bash build.sh "$w" reverse
export PYTHONDONTWRITEBYTECODE=1
python3 - "$w" <<'PY'
from pathlib import Path
from reverse import reverse
import sys
w=Path(sys.argv[1])/'short'
w.mkdir(exist_ok=True)
(w/'actual.rs').write_text(reverse(Path('actual.rs').read_text()))
(w/'examples.rs').write_text(Path('examples.rs').read_text().replace('0..3{','2..3{').replace('in 0..3 {','in 2..3 {'))
PY
rustc -D warnings --edition 2021 -C opt-level=3 -C overflow-checks=yes -C debug-assertions=yes "$w/short/examples.rs" -o "$w/short/ex"
"$w/short/ex" |tee back.txt
rustc -D warnings --edition 2021 -C opt-level=2 changed.rs --extern "mibz2=$w/libreverse.rlib" -o "$w/change_reverse"
python3 altered.py "$w"/change_{open,reverse} |tee aback.txt
python3 pair.py "$w" "$d"
python3 direction.py |tee direction.txt
