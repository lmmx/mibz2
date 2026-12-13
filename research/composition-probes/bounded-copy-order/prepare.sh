#!/usr/bin/env bash
set -eu
ref=a18959da0d325b17d8b65197d189c2b97771c46a
p=research/inverse-floor
origin=$PWD
d=${1:?private empty work directory}
mkdir -p "$d"
d=$(cd "$d" && pwd)
git archive "$ref" "$p" | tar -x -C "$d"
w="$origin"/corpora/wikidata.bz2
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $w" | sha256sum -c -
bzip2 -dc "$w" > "$d/raw"
echo "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf  $d/raw" | sha256sum -c -
cd "$d/$p"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic pivot.cpp -o "$d/pivot"
"$d/pivot" "$w" ports.tsv guided.tsv "$d/pivot.bz2" "$d/circuits.tsv" > "$d/pivot.tsv"
cmp circuits.tsv "$d/circuits.tsv"
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic joined.cpp -o "$d/joined"
"$d/joined" "$w" "$d/pivot.bz2" "$d/joined.bin" > "$d/joined.tsv" 2> "$d/joined.log"
echo "7df180cc9731143e958e63408372db2eee9dc325d359a80e80256cb9cdc9fc43  $d/joined.bin" | sha256sum -c -
