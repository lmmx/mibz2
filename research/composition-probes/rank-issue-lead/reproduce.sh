#!/bin/bash
# Repository root, Linux x86-64. Use an allowed logical CPU as argument.
set -euo pipefail
cpu=${1:-2}
p="$PWD/research/composition-probes/rank-issue-lead"
pin=02c92e2fc376bd95ebad95ba0b3991c8f0306ade
mkdir -p target
z=$(mktemp -d "$PWD/target/issue.XXXXXX")
echo "Results under $z"
mkdir -p "$z"/{target/floor,corpora}
f="$z/research/inverse-floor"
git archive "$pin" research/inverse-floor | tar xf - -C "$z"
echo '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2' | sha256sum -c -
cp corpora/wikidata.bz2 "$z/corpora/"
bzip2 -dc "$z/corpora/wikidata.bz2" > "$z/clean"
echo "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf  $z/clean" | sha256sum -c -
flags=(-std=c++20 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt -O3)
(
    cd "$f"
    bash phase.sh 2
    bash reflect.sh 2
    bash room.sh
    sha256sum -c "$p/../direct-rank-load/pins.sha256"
    g++ "${flags[@]}" shorten.cpp -o ../../target/tight
    ../../target/tight ../../target/floor/{room,phase,saving}.bin saving > "$z/saving.tsv" 2> "$z/saving.log"
    grep saving.bin tight.hash | sha256sum -c -
    g++ "${flags[@]}" reorder.cpp -o ../../target/reorder
    ../../target/reorder ../../corpora/wikidata.bz2 ../../target/floor/{saving,reorder}.bin > "$z/reorder.tsv" 2> "$z/reorder.log"
    grep reorder.bin reorder.log | sha256sum -c -
)
g++ "${flags[@]}" -I"$f" "$p/lead.cpp" -o "$z/lead"
taskset -c "$cpu" "$z/lead" "$z/target/floor/reorder.bin" > "$z/lead.tsv"
python3 "$p/summary.py" "$f/front.tsv" "$z/lead.tsv" > "$z/lead.txt"
cmp "$p/results/lead.txt" "$z/lead.txt"
g++ "${flags[@]}" -I"$f" -fno-pie -no-pie "$p/writer.cpp" -o "$z/writer"
taskset -c "$cpu" "$z/writer" "$z/target/floor/reorder.bin" "$z/clean" "$z/costs.tsv" > "$z/writer.tsv"
cmp <(gzip -dc "$p/results/costs.tsv.gz") "$z/costs.tsv"
python3 "$p/prices.py" "$z/lead.tsv" "$z/costs.tsv" "$z/writer.tsv" | tee "$z/prices.txt"
