# First returns in occurrence order

10 December 2026 · [Checker](ordinal.cpp) · [Per block](blocks.csv) · [Totals](summary.csv)

**Can the endpoints be acquired without building the full retained successor table?** Yes. In a different coordinate system both endpoints are available while merging two ordered streams. Remove the selected states during this merge. The cost is matching chain entrances, following any selected interiors and spelling the combined words.

## Two endpoints from two cursors

Keep the thick-strip induction and the same retained set as Open. At retained rank x let L[x] be the incoming byte, f(x) the next retained rank and w(x) the complete word emitted on that step. In a fixed alphabet order, let C[a] count retained letters in earlier byte classes.

* d(x) = C[L[x]] + the zero-based occurrence number of L[x] in the retained L stream. This is a cursor per byte.
* k(x) = C[b] + the zero-based offset in byte b's queue read by x's wiring band, where b is the last byte of w(x). This is a cursor per band.

Open consumes each queue in stable occurrence order. Consequently **k(x) = d(f(x))**. Both d and k advance by one along an intersection of a retained run and a wiring band. Thus emit the labelled edge d(x) → k(x) directly. The queue's entries are unnecessary. The two cursors need no successor lookup or global text positions.

The intended construction replaces the output-queue machinery and the full forward wiring pass. During the original run pass write the retained L bytes sequentially, or reread the thin runs later. After elimination traverse the top list first. Keep the original byte cuts and dictionary order, saving each node's first band index and offset in the dead top link and word fields once the top successor and word are consumed. Traverse the still-live bottom list in rank order and zip its bands with retained L. This replaces the old bottom coordinate assignment. The swap of traversals is a proposed implementation. The checker grants bottom order by sorting spans. This has a real cost if implemented literally.

## Consume selected states during wiring

Choose a byte set S, put its classes last in C, and keep every original anchor. Move the at most 16 exceptional ports to the retained prefix by a small permutation of ordinal names. Let T be this prefix. The checker uses a dense oracle for that compaction. A production implementation must price the exclusions and anchor translation.

For each edge d → k with word w, write exactly one item.

* Both in T. Write final edge at d with target k and word w.
* Only d in T. Write entrance (d,w) into heads[k].
* d in S. Write continuation (k,w) into tails[d].

Scan the two S arrays together. For each occupied head append words starting with the corresponding tail and continue through S until the first return to T. Write one combined edge at the head's T source. Since f is a single cycle on these trusted blocks and the primary is retained, each S state belongs to exactly one such path. All continuations are used once. The other T rows already have final edges. Reading the new cycle from the primary therefore emits the same bytes in order. A general implementation must handle other cycles and rejected blocks separately.

For **banana$**, treating $ as the unique smallest byte, every row is retained. L = annb$aa and the primary rank is 4. Protect only that primary for the example. For S = {n} the vectors d and k are [1,5,6,4,0,2,3] and [0,1,2,3,4,5,6]. The emitted words in rank order are the letters of $aaabnn. The two heads at 5 and 6 start at 2 and 3 with word n. The corresponding tails land at 1 and 2 with word a. The resulting 5 reads are 0 → 4 → 3 → 2 → 1 → 0 with words b, a, na, na, $. The ordinary seven-edge table is unnecessary. The 16-anchor stock rule is used on Wikidata.

## What the trace says

The [earlier dictionary oracle](../../../open_walk_skip/lane_dictionary.hpp) provides checked band spans and a separate reference graph. Construction of the two streams uses the run records and band spans. Every resulting edge and complete spelling is checked against an independent walk of the uncontracted graph. The reconstructed cycle is checked against all pre-RLE1 bytes. The original columns also pass the existing dense decoder and CRC check. The reference graph, sort, arbitrary-width edge structs, dense compaction, exact string hashing and vectors are for this structural census only.

| S, excluding anchors | Outer visits | S states removed | Paths entering S | Extra S-to-S links | Distinct compound bytes |
|---|---:|---:|---:|---:|---:|
| Hyphen, space, double quote | 24,573,498 | 1,994,083 | 1,981,788 | 12,295 | 1,377,737 |
| Even ASCII digits | 19,636,781 | 6,930,800 | 4,687,475 | 2,243,325 | 31,159,728 |
| All ASCII digits | 13,038,236 | 13,529,345 | 4,923,942 | 8,605,403 | 88,699,323 |

Each chain's first tail is at the same ordinal as its head. The other links require dependent retrieval in the builder. Counting outer visits and those interior links equally leaves exactly one step saved per entrance, at best 18.53% for digits. This ignores different levels of parallelism and ignores the aligned first tail's traffic. There are 168,447,295 raw bytes in the digit compounds. Spelling them all before deduplication risks doing most of inversion twice. Retaining all old codes and assigning one new code per distinct compound overflows the 31-bit payload on block 146 in this arm. Fields in the CSV use one-based block IDs. The multi count is paths traversing at least two S states. Maximum parts includes the initial T word. Distinct means equality of full combined bytes within each block, without considering reuse of prior dictionary entries.

**Cheap discriminator.** Give compound spelling for free and replay the full data movement from the first run pass. Charge flat L or the second run pass, band traversal, exception handling, heads initialization, scattered writes, continuations, compact T writes and the remaining walk. Compare with paid queues and stock wiring under the same cache and instruction scopes. Try the even digits as an intermediate size. A loss already under free spelling stops that version. A win still has to cover making and emitting the compound words, fitting their codes and preserving the real output path. No timing claim follows.

## Reproduce

Use Python 3 and g++ with assertions enabled on the twelve pinned local windows, ordered w00 through w11. From the repository root, with windows set to the input directory, run

```sh
set -eu
b=docs/journal/2026-12-08-routing-and-spelling
d="$b/allsup_symmetry/reread"
p="$b/allsup_symmetry/leap/ordinal"
v="$(mktemp -d)"
python3 -B "$d/prepare.py" "$v/gen"
g++ -std=c++17 -O3 -I"$v/gen" -I"$d" -I"$b/open_walk_skip" \
    -I"$b/bwt_surface_and_output_cuts/grammar" "$p/ordinal.cpp" -o "$v/ordinal"
"$v/ordinal" "$windows"/w??.bin > "$v/blocks.csv"
python3 -B "$p/sum.py" "$v/blocks.csv" "$d/blocks.csv" > "$v/summary.csv"
for f in blocks summary; do cmp "$v/$f.csv" "$p/$f.csv"; done
```
