#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
d=research/synthesis/diagonal
w=${1:?absolute directory for scratch}
mkdir -p "$w"
for pin in a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a 41c03a5b22d630adb171231f5225da348b8055af; do
  git cat-file -e "$pin^{commit}" || git fetch --no-tags origin "$pin"
done
git archive a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a windows | tar -xC "$w"
git archive 41c03a5b22d630adb171231f5225da348b8055af admitted-bwt | tar -xC "$w"
python3 - "$w/admitted-bwt" <<'PY'
import hashlib,json,sys,pathlib
d=pathlib.Path(sys.argv[1])
b=json.loads((d/'manifest.json').read_text())['blocks']
assert len(b)==6
for r in b:
    assert hashlib.sha256((d/r['file']).read_bytes()).hexdigest()==r['sha256']
PY
j=docs/journal/2026-12-05-algebra-of-computational-structures
sed "/corpus.update(stream)/a\        (output / (w['name'] + '.bz2')).write_bytes(stream)" "$j/assembly-checks/assembly_open_prepare.py" >"$w/recover.py"
python3 "$w/recover.py" "$w/windows/wikidata-20261019" "$w/blocks"
cat "$w"/blocks/w??.bz2 >"$w/wiki.bz2"
inc=docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" "$d/verify.cpp" -o "$w/verify"
"$w/verify" "$w/blocks" "$w/admitted-bwt" >"$w/projection.csv"
cmp "$d/projection.csv" "$w/projection.csv"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" "$d/ports.cpp" -o "$w/ports"
"$w/ports" "$w/blocks" >"$w/ports.csv"
cmp "$d/ports.csv" "$w/ports.csv"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" "$d/run.cpp" -o "$w/run"
"$w/run" "$w/blocks" >"$w/recipe.csv"
cmp "$d/recipe.csv" "$w/recipe.csv"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" "$d/cut.cpp" -o "$w/cut"
"$w/cut" "$w/blocks" >"$w/cut.csv"
cmp "$d/cut.csv" "$w/cut.csv"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" "$d/queue.cpp" -o "$w/queue"
"$w/queue" "$w/blocks" >"$w/queue.csv"
cmp "$d/queue.csv" "$w/queue.csv"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" "$d/local.cpp" -o "$w/local"
"$w/local" "$w/blocks" >"$w/local.csv"
cmp "$d/local.csv" "$w/local.csv"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" "$d/seam.cpp" -o "$w/seam"
"$w/seam" "$w/blocks" >"$w/seam.csv"
cmp "$d/seam.csv" "$w/seam.csv"
