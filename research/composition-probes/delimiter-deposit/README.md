# Parallel widths from the delimiters already in the block

The PDEP mask for one run of k bits consists of k consecutive ones.
For a group of literals, put consecutive masks at increasing byte
offsets. A terminal one is already present at each literal, so PDEP
of the nonzero bitmap into that mask recovers the widths in parallel.
The rank bytes are the PEXT of the untransformed symbols with byte
masks derived from the same delimiter pattern.

First executable screen. Use Rust 1.99.1 on x86-64 with BMI2, AVX2,
BMI1, LZCNT and POPCNT. From here, with W the verified Wikidata file
and master plus branches physical-invention and research/retained-rank-events
fetched, choose an empty output directory.

```sh
d=$(mktemp -d)
for x in "given 16 95381" "word32 24 311229" "ahead 24 849321"
do
    set -- $x
    python3 -B stage.py "$d/$1" micro "$1"
    taskset -c 2 "$d/$1/probe" "$W" "$2" "$3" >"$d/$1.log"
done
python3 stats.py "$d"/*.log
```

Given supplies dense literal ranks and widths. It charges the exact
MTF state transition and downstream scatter. Both word and plane are
oracles only, respectively interleaved words and separate arrays.
Stock is the production compact decoder and Slot8. Gap is #3461.
All runs measure through the first pass, with reused scratch, and
verify the induced edges and raw output before timing. This excludes
entropy and the rest of decoding from all stage measurements.
