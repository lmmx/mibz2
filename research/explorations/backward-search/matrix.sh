#!/bin/sh
# The VM timing matrix: both builds, 1 and 4 workers, count and lines, three selectivities, both
# corpora; ABAB-interleaved arms (baseline = decode_parallel + memmem; stream = the shipped
# in-memory parallel reader searched as it lends blocks; parallel and serial = the search's two
# routes). Usage: matrix.sh REPS OUTDIR
set -e
R=$1; O=$2; mkdir -p $O
for build in default jcc; do
  B=target/release/examples/bwt_search_bench; [ $build = jcc ] && B=target/jcc/release/examples/bwt_search_bench
  for w in 4 1; do
    for ans in count lines; do
      $B time corpora/wikidata-x4.bz2 $R $w $ans 'Douglas Adams' Berlin '"P31"' > $O/wikidata-$build-w$w-$ans.tsv
      $B time corpora/text-x4.bz2 $R $w $ans 'Douglas Adams' mathematically 'let ' > $O/text-$build-w$w-$ans.tsv
    done
  done
done
