#!/bin/bash
# Independent check of research/inverse-floor/uncross.md (CR a, 0c6693466b).
# Run from the repository root with the pinned corpus at corpora/wikidata.bz2
# (bench/wikidata.py fetch + build rebuilds it from the bench-data windows).
set -euo pipefail
d=research/synthesis/uncross-bound-review
t=target/uncross-bound-review
mkdir -p "$t"
echo '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2' | sha256sum -c -
rustc --edition 2021 -O -C debug-assertions -C overflow-checks "$d/indep.rs" -o "$t/indep"
rustc --edition 2021 -O -C debug-assertions -C overflow-checks "$d/small.rs" -o "$t/small"
"$t/indep" corpora/wikidata.bz2 "$t/lap0.tsv" "$t/decoded"
LAP_SHIFT=1 "$t/indep" corpora/wikidata.bz2 "$t/lap1.tsv" /dev/null
python3 -c 'import bz2,sys; sys.exit(bz2.decompress(open("corpora/wikidata.bz2","rb").read())!=open(sys.argv[1],"rb").read())' "$t/decoded"
diff -u "$d/indep-lap0.tsv" "$t/lap0.tsv"
diff -u "$d/indep-lap1.tsv" "$t/lap1.tsv"
{ "$t/small" 2 11; "$t/small" 3 8; } | diff -u "$d/small-original-range.txt" -
{ "$t/small" 2 14; "$t/small" 3 10; "$t/small" 4 8; "$t/small" 5 7; } | diff -u "$d/small.txt" -
python3 -B "$d/compare.py" | diff -u "$d/compare.txt" -
