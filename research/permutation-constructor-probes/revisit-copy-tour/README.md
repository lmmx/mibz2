# An online revisit-copy tour: exact, and about forty times too slow

**STOP.** The tour starts at the primary row with only the run table, discovers each band of the
first-return map on its first visit, and copies every revisit from earlier output. It is exact on
all 233 Open Wikidata blocks. It deletes Open's strips, arena, elimination, seal and links. It
still costs about 38 times the inverse it would replace on this VM (projected 7.4 s of x1 CPU
against 187 ms allowed), after its one registered rescue. No `src/`, queue or release change.
The frozen rules are in [PLAN.md](PLAN.md).

## The idea

Open builds the whole first-return map before the tour can emit a byte. Most of that information
is the band dictionary. The online tour instead builds only what the text has reached. On a
retained row's first visit it walks the row's word through the strips, one run piece at a time.
Each row it passes starts an **itinerary class**: the rows that pass the same pieces up to the next
retained row. [Itinerary.lean](Itinerary.lean) proves, for any map that translates each piece of
an interval tiling, that such classes are intervals and that `k` steps keep every row's offset
(`iter_translate`), so they spell the same bytes (`same_bytes`). A later visit to a known band,
or a walk that reaches a known strip class, copies that class's earlier output and resumes at its
exit plus the offset. Bounds are found after each walk by intersecting the pieces' bounds from
the end. There is no free oracle: the body reads the last column and `origPtr` only.

## The count that decides it

Every class has to be walked once, by the first walk that enters it, because nothing earlier
can be copied. That bounds every visit order and lane count from below
([census.tsv](census.tsv), all 233 blocks, `census/`):

| 233 Open blocks, x1 | count |
|---|---:|
| rows n | 209,697,662 |
| retained rows m (= tour length) | 26,567,581 |
| retained classes (bands) | 14,353,363 |
| strip classes | 68,601,838 |
| **classes, the walks' floor** | **82,955,201** (0.40 n, 3.1 m) |
| distinct band bytes, flat | 83,757,271 (0.40 n); over 16 bytes 65,680,996 |

Strip rows fall into classes of 2.67 rows on average: a strip row's remaining path to the next
retained row is almost private to it. Elimination never forms that partition. It composes whole
strips and keeps sharing at the level of retained rows (1.8 M nodes, 2.67 M steps).

At the frozen most favourable price, the 0.51 ns chase floor, the floor is 42.3 ms against 62.4
ms of deletable work, so the rule required a body.

## The body

[body/](body/) is safe Rust: run pieces in F order, a piece's row found by a rank over a bitmap
of piece starts, retained ranks and bands in rank arrays, and strip classes in a row map. Its
output equals an independent psi walk on all 233 blocks. It makes 16,508,573 first visits (bands
that straddle two thin runs are split), walks 86,391,586 rows, and serves 10,059,008 visits and
948,650 walk tails as copies.

One core of a 4-vCPU Xeon VM, the shipped `OpenCells` decode of the same symbols in the same
interleaved rounds (one warm-up, nine timed):

| | body / (open - front) | projected x1 ms (x 195.25) | body ns per walked row |
|---|---:|---:|---:|
| v1, nearest-start class lookup | 44.9 [30.4, 80.7] | 8,773 | 94.0 |
| v2, the rescue: one-load class map | 37.7 [25.1, 77.3] | 7,352 | 91.0 |
| allowed | | 187.20 | |

The rescue removed a scan that could read a whole unknown strip; it changed little. Each walked
row is a chain of dependent loads over megabytes: the piece rank, the piece, the class map. A
single online tour is one such chain. Open's construction is sequential, and its chase reads one
L2-resident link per visit across 8 to 12 lanes. Even with eight independent lanes and i9 L3
latency (10.3 ns a dependent load), three loads per walked row would cost about 330 ms for 86 M
rows, five times the 62.4 ms of work it deletes.

## What this closes, and what it leaves

- Closed: online first-visit construction whose copy unit is an exact itinerary class, in any
  visit order and any number of lanes (the 83 M floor), and these bodies. It is the online case
  of `V9-V11` row-level demand-driven construction (STOP, 5.5x) and of #4010's nested strip
  composition, with the count that explains both.
- Not closed: sharing coarser than a row's class. A copy that shares bytes but not the itinerary
  needs its exit rank separately, which is #4010's open requirement for LZ77-like copies.
- Times are from a VM; the open-minus-front difference is noisy (225 to 437 ms). The verdict
  needs only the order of magnitude. Body output stops before RLE1 and CRC, which favours it.
- Bands are cut at thin-run boundaries in the body, which adds 2.2 M first visits over the floor.

## Reproduce

```sh
d=research/permutation-constructor-probes/revisit-copy-tour
cargo build --release --manifest-path $d/census/Cargo.toml
cargo build --release --manifest-path $d/body/Cargo.toml
$d/census/target/release/revisit-copy-census corpora/wikidata.bz2 research/cost-map/results/block-costs.tsv > $d/census.tsv
$d/body/target/release/revisit-copy-body corpora/wikidata.bz2 research/cost-map/results/block-costs.tsv 9
(cd research/lean-bwt && lake env lean ../permutation-constructor-probes/revisit-copy-tour/Itinerary.lean)
```

Run from the repository root. `corpora/wikidata.bz2` is the corpus of
`bench/wikidata.json` (SHA-256 checked; built from `origin/bench-data` with `examples/windows`).
The body binary is built with `V2 = true`; set it false in `body/src/lib.rs` for v1.
