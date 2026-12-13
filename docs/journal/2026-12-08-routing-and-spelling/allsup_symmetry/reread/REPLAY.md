# Reproducing the address tests

Use the local 12 pinned Wikidata windows in w00 to w11 order. The six Rust graph exports are [described here](../rounds/stock/README.md#export-the-restored-graph). Keep assertions enabled. The instruction comparison uses GCC 14.2, GNU binutils 2.44, Python 3.12 and the [earlier x86-64 Skylake counter](../../open_walk_skip/instruction/count.py). The other tests use standard C++17 and Python 3. The packed three-byte control assumes little endian.

From the repository root, set `windows` and `dumps` to the respective directories.

```sh
set -eu
b=docs/journal/2026-12-08-routing-and-spelling
d="$b/allsup_symmetry/reread"
t="$(mktemp -d)"
python3 -B "$d/prepare.py" "$t/gen"
for name in mixed post fused; do
    g++ -O3 -std=c++17 -I"$t/gen" -I"$d" -I"$b/open_walk_skip" \
        -I"$b/bwt_surface_and_output_cuts/grammar" "$d/$name.cpp" -o "$t/$name"
    "$t/$name" "$windows"/w??.bin > "$t/$name.csv"
done
python3 -B "$d/cover/price.py" "$windows"/w??.bin > "$t/price.csv"
python3 -B "$d/tiles.py" "$dumps" > "$t/tiles.csv"
cmp "$d/tiles.csv" "$t/tiles.csv"
g++ -O3 -std=c++17 "$d/annihilator.cpp" -o "$t/ann"
"$t/ann" "$dumps" > "$t/annihilator.csv"
cmp "$d/annihilator.csv" "$t/annihilator.csv"
python3 -B "$d/reduce.py" "$t/mixed.csv" "$t/price.csv" "$t/result" "$t/post.csv" "$t/fused.csv"
for name in blocks summary wiring; do
    cmp "$d/$name.csv" "$t/result/$name.csv"
done
```

The [window-minimum](minima/README.md), [header](cover/README.md) and [code-name](cyclic/README.md) notes give the separate controls. The recovered source was local, in `Allsup07PhD-complete(2).zip`, under `01-Recovered-v2`. SHA-256 of the recovered v2 Markdown was `6e6c85f09694b4467708b77569f9198c9916cea9bd8058b1790bb9ae519d540a` and of the TeX was `44d2b8963c00dbbbbc9d6c94218a8ad4f759ae1f13257c7857db8f29d78a1abb`. Neither file is required to rerun the experiments.

## What is charged

[prepare.py](prepare.py) instruments scratch copies of the already checked [band generator](../../open_walk_skip/lane_dictionary.hpp) and [lane replay](../../open_walk_skip/lane_scale.cpp). The edits assert single matches. [mixed.cpp](mixed.cpp) checks the representations in [layout.hpp](layout.hpp) against the graph at each issued access. A logical rank tape drives the checker. A decoder would carry the new physical IDs directly. The logical comparison arrays, oracle, testing of window keys, preprocessing and unused capacity are excluded from walk traffic. The two addressed cells of a seven-slot group share a line and count as one demand on it. A side lookup is additional. A four-byte read across two lines charges both. Output storage here covers the active segments, full and tail slab traffic and chunk map through assembly. The replay verifies RLE1 and CRC but excludes final decoded destination writes, executable code, prefetch, writebacks and other workers.

* [blocks.csv](blocks.csv) uses one-based replay numbers for the 233 blocks. Subtract one for the admitted-block IDs. The first seven layout columns are mixed fills at offset zero. Header payload is in bytes. The four instruction columns count the unconverted walk, post-wire pack, converted walk and its scalar assembly. Optimal and LRU columns count only the minimum-layout build trace. The last three totals start at the first wiring store.
* [summary.csv](summary.csv) sums each layout separately per offset. Peak, maximum aliases and maximum escapes are maxima. Solo denotes an edge-only cache. Matches counts forced adjacent pairs for the one-edge layouts. Map reads count only the minimum finder and label assignment. A zero in an unrelated column makes no claim of free construction.
* [wiring.csv](wiring.csv) begins cold and carries the same cache through stores and assembly. Every edge store allocates. The map and bitmap have separate aligned regions. The simulated integer map stores the odd slot's pair number plus one, reserving zero for unassigned. Its modelled width is two bytes when k ≤ 65,535 and four otherwise. One bit per potential slot records vacancies. Charge both initializations, updates, scans, both translations when needed and anchor mapping. The test does not charge the work to recover the two ordered input substreams from the original byte queues. It excludes other induction, dictionary construction and queue traffic in all arms. The result is a comparison for this stream, with no claim that omitted traffic cancels in the real decoder.
* [cover/price.py](cover/price.py) compares two instantiations of the same C++ lane kernel in one binary. It checks every restored packed edge and the assembled output, and checks escape counts against band-order generation. The post-pass packer appends exceptions in rank order. The mixed model appends them at group completion during band production. Reads of the same escape can thus have different neighbours. No instruction cost is assigned to allocation or original wiring. No skip logic is active. First-window per-instruction and basic-block counts agree. The 233 ordinary walk and assembly counts reproduce the earlier [four-lane control](../../open_walk_skip/instruction/scale.csv) individually. This is a C++ screen, with no claimed Rust instruction delta.

The first window of mixed and fused was additionally built with `-O1 -fsanitize=address,undefined -fno-omit-frame-pointer -fno-pie -no-pie`. Both CSV prefixes matched. [annihilator.cpp](annihilator.cpp) checks all 8,190 binary words of lengths one through twelve against the independent rank of the matrix of rotations before using polynomial GCD on the six exports.

## What the post-pass bound covers

Assume disjoint line-aligned 32-bit arrays, normal write allocation, and a pass **after** an original edge table has been wired. A reference missing in cache costs one fill even for a store. Let C = 4,096 lines. Give the builder any C lines at entry for free. An optimal cold simulation can emulate that start with at most C extra compulsory fills. Also give the resulting walk up to C fills of credit against its own cold LRU run. For each set, a repeated line's hit depends only on intervening distinct lines since its last touch. Only first touches to initially resident lines can improve. These two allowances sum to 1,908,736 across the 233 blocks. Compare with the cold original walk, which also favours the rewrite.

1. **Halves.** Reading old edges and writing new edges needs two lots of 1,660,579 distinct lines. The explicit 32-bit map of floor(m/2) values needs another 830,339. Deducting both warm allowances leaves 2,242,761 against 2,055,305 saved at best. This argument does not cover narrower maps, overwriting the original array or fused production.
2. **Minimum of eight.** [post.cpp](post.cpp) first reads packed successors in rank order and scatters the inverse. It records the actual capped searches, the inverse accesses for assignment and the stores of labels. Finally each source reads its edge, its own new label, the target's new label and writes the relocated edge. The precise order and four arrays matter. This grants free initialization, scratch allocation and anchor translation. The measured trace has 7m references plus the independently checked search and backfill count.
3. **Optimal replacement for that trace.** At every reference keep at most C lines with the earliest future demands, including the current line as a candidate for bypass. With write allocation charged on a miss, allowing immediate bypass only helps. To see optimality, exchange a retained farther use for an omitted nearer one. Until the nearer use the farther one is unneeded. At the nearer use a saved miss pays for any later reload of the farther one. Continue from their next agreement. The implementation stores future time indices and compares against exhaustive choices on all 16,384 length-seven traces over four symbols at capacities one through three. The four-way control instead places the four aligned arrays consecutively and uses LRU.

These are lower bounds on fills of the named traces and storage assumptions. Changing the construction, eliminating arrays, changing the order or using nonallocating writes requires a new comparison. There is no inference of elapsed time from a fill count.
