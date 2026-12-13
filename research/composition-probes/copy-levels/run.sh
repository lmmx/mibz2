#!/usr/bin/env bash
# Repository root. Pin this script to one permitted CPU. Audit mode has no timing.
set -euo pipefail
dest=${1:?provide a new private directory}
mkdir "$dest"
d=$(cd "$dest" && pwd)
p=$(dirname "$0")
base=research/composition-probes
ref=a18959da0d325b17d8b65197d189c2b97771c46a
lev=97e537db228dbafdcd10e7d9c0d8f90bfc418cb2
case ${2:-audit} in
    audit|screen) ;;
    *) exit 2 ;;
esac
check() {
    printf '%s  %s\n' "$1" "$2" | sha256sum -c - >&2
}
check 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 corpora/wikidata.bz2
bash "$base/bounded-copy-order/prepare.sh" "$d/book" >&2
check 7df180cc9731143e958e63408372db2eee9dc325d359a80e80256cb9cdc9fc43 "$d/book/joined.bin"
check 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf "$d/book/raw"
git archive "$lev" research/inverse-floor | tar -xf - -C "$d"
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic \
    -I "$d/research/inverse-floor" "$p/marked.cpp" -o "$d/marked"
"$d/marked" corpora/wikidata.bz2 > "$d/marked.txt"
check 9cb37fe00466b2989c375d6e02e9de14c21b8114c0598df3486866e45788f891 "$d/marked.txt"
export CJ="$d/deps"
mkdir "$CJ"
for name in lengths gradespay service; do
    git show "$ref:research/inverse-floor/$name.rs" > "$CJ/$name.rs"
done
{
    sed -n '136,145p' "$CJ/gradespay.rs"
    sed -n '1,11p' "$CJ/service.rs"
} > "$CJ/parts.rs"
opts=(--edition 2021 -C target-cpu=skylake -O -D warnings)
rustc "${opts[@]}" --test "$p/orders.rs" -o "$d/unit"
"$d/unit" >&2
rustc "${opts[@]}" "$p/orders.rs" -o "$d/orders"
args=("$d/book/joined.bin" "$d/book/raw" "$d/marked.txt")
if [[ ${2:-audit} = audit ]]; then args+=(audit); fi
"$d/orders" "${args[@]}" > "$d/rows.tsv" 2> "$d/bounds.txt"
cmp "$p/bounds.txt" "$d/bounds.txt"
if [[ ${2:-audit} = screen ]]; then python3 -B "$p/score.py" "$d"; fi
python3 -B "$p/edges.py" "$d/marked.txt" > "$d/edges.txt"
cmp "$p/edges.txt" "$d/edges.txt"
echo "All outputs and bounds checked"
