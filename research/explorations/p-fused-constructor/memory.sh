#!/usr/bin/env bash
# memory.sh SCRATCH ARM. Run from the repository root after probes.py.
set -euo pipefail
root=$(cd "$1" && pwd)
arm=$2
d=$(cd "$(dirname "$0")/../compressed-front-end" && pwd)
dir=$root/results/$arm
mkdir -p "$dir" "$root/compare-$arm"
ln -sf "$root/bin/split-S" "$root/compare-$arm/split-S"
ln -sf "$root/bin/split-$arm" "$root/compare-$arm/split-G"
ordinary=(research/composition-probes/a6b-aos6fp-ship-i9/corpora/{text,runs,pattern}.bz2 research/pooled-division/corpora/{records,random}.bz2 research/composition-probes/middle-workers-open/onebyte.bz2)
inputs=("$root"/cases/*.bz2 "${ordinary[@]}" corpora/wikidata.bz2 target/cfe-join/in/h06.bz2)
m() { python3 -B "$d/guarded/memory.py" "$root/compare-$arm" "$@"; }
m 1 0 "${inputs[@]}" >"$dir/one.tsv"
RETAINED=1 "$root/bin/split-$arm" 1 1 "${inputs[@]}" >"$dir/idle.txt"
for n in 2 4 10; do
    m "$n" 0 "$root/cases/multi-$n.bz2" "$root/cases/witness.bz2" "$root/cases/down-3.bz2" "$root/cases/handoff.bz2" --control >"$dir/n$n.tsv"
done
