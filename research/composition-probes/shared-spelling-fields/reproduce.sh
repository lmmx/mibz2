#!/usr/bin/env bash
# From the repository root, with the pinned corpus and both git objects.
set -euo pipefail
p=$(cd "$(dirname "$0")" && pwd)
origin=b9938c064c37b025d2888df2d188c7d6f9f67847
library=fc5336ce5aa3408eba2c32871bcaf447480eb6cb
mkdir -p target
z=$(mktemp -d "$PWD/target/priced-fields.XXXXXX")
echo "Working in $z"
mkdir -p "$z"/{corpora,target/floor}
git archive "$origin" research/inverse-floor | tar -xf - -C "$z"
git archive "$library" src | tar -xf - -C "$z"
cp corpora/wikidata.bz2 "$z/corpora/"
git show "$origin:research/inverse-floor/rootline.log" > "$z/reference"
(
    cd "$z"
    echo '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2' | sha256sum -c -
    bzip2 -dc corpora/wikidata.bz2 > raw
    echo '3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf  raw' | sha256sum -c -
    rustc --edition=2021 --crate-type=rlib --crate-name mibz2 -O src/lib.rs -o libmibz2.rlib
    cd research/inverse-floor
    bash rootline.sh
    grep 'rootline[12].bin' "$z/reference" | sha256sum -c -
)
d="$z/target/floor"
rustc --edition=2021 -D warnings -O "$p/geometry.rs" -o "$z/geometry"
"$z/geometry" "$d" > "$z/shape.txt" 2> "$z/selected"
cmp "$p/results/shape.txt" "$z/shape.txt"
test "$(cat "$z/selected")" = 16
flags=(--edition=2021 -C opt-level=3 -C target-cpu=native -D warnings)
rustc "${flags[@]}" --extern "mibz2=$z/libmibz2.rlib" "$p/price.rs" -o "$z/price"
rustc "${flags[@]}" "$p/cursor.rs" -o "$z/cursor"
nm -C "$z/cursor" | grep ' cursor::deposit' > "$z/entries"
test "$(wc -l < "$z/entries")" = 1
for exe in price cursor; do
    objdump -dC -Mintel --no-show-raw-insn "$z/$exe" > "$z/$exe.asm"
done
if [[ ${1-} = check ]]; then
    # Unchanged verdicts. Reproduce the data checks from archived local samples.
    cp "$p"/results/{prices,cursor}-{1,3} "$z/"
else
    for cpu in 1 3; do
        taskset -c "$cpu" "$z/price" "$d" "$z/raw" > "$z/prices-$cpu"
    done
    for cpu in 1 3; do
        taskset -c "$cpu" "$z/cursor" "$d" > "$z/cursor-$cpu"
    done
fi
"$z/cursor" "$d" distinct > "$z/distinct.txt"
cmp "$p/results/distinct.txt" "$z/distinct.txt"
python3 -B "$p/report.py" "$z" > "$z/summary.txt"
python3 -B "$p/cost.py" "$z" > "$z/cost.txt"
if [[ ${1-} = check ]]; then
    for s in summary cost; do
        cmp "$p/results/$s.txt" "$z/$s.txt"
    done
fi
cat "$z/summary.txt" "$z/cost.txt"
