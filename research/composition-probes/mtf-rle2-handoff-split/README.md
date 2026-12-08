# Where does real MTF/RLE2's 19.72 ms go? Splitting the handoff at its exact boundaries

Investigation `decoder-composition--mtf-rle2-handoff-split` (decoder-composition lead 6a).
Registered 7 December 2026, **before any timing**. Diagnostic oracle screen: no production path,
adoption or release gate changes.

## Question

In the copy-free crossing setting (scanning and construction ideal, segment codes and order
supplied, the unread edge scratch copy skipped, the shipped 10T/8W plan), the real-MTF run
(`../oracle-crossing-composition/mreal/`, bundle `oracle-crossing-mreal/run-20261207T013247Z.tar.gz`,
pin `d8425ffa`) measured real MTF/RLE2 (`SCa0`, 82.75 ms) against the supplied run records
(`SCMa0`, 63.03 ms): 19.72 ms of the 20.85 ms headroom and +0.238 GB per decode, priced as one
handoff. This run splits that handoff at its exact boundaries, in the same setting:

| arm | MTF/RLE2 input | what runs for real in the MTF/RLE2 stage |
|---|---|---|
| `SC` | the symbols | everything; shipped walk, edge scratch copy (**control**, as before) |
| `SCa0` | the symbols | (i) `runs::front` (AVX2): token bitmaps, width arithmetic, list updates, records |
| `SCa0t` | a supplied run shape, **and the tokens read** | (ii) the token array streamed and its run symbols counted; list updates, labels, records |
| `SCa0s` | a supplied run shape **only** | (ii) list updates, labels, records; **the RUNA/RUNB tokens are skipped** |
| `SCMa0` | supplied run records (factor M) | (iii) nothing: the records are handed over (`Arc<[u16]>`) |

All arms after `SC` are `SCa0`'s setting with only the MTF/RLE2 input changed.

**The run shape** (`src/runs/shape.rs`): RUNA/RUNB already fix where each BWT run starts and how
wide it is. Per block, the shape is the opening run's width and, for each literal (nonzero MTF
rank) in order, one `u16` entry `nn << 8 | width`, where `nn = min(s - 1, 255)` is the rank's list
index and `width` (1..255 rows) is the run the literal opens: its own row plus the rows its
following RUNA/RUNB symbols code. Widths over 255 rows are escaped to a side array of `u32`. The
shape is the same size as the run records (one `u16` per literal against one per record) but
carries the **rank** where the records carry the **byte**: resolving labels is left to the arm.

**What arm (ii) reads, as the lead requires it stated.** `SCa0s` **skips** the RUNA/RUNB tokens:
it reads only the supplied shape. It therefore prices a different input representation, not only
free width arithmetic; a real producer would have to supply exactly the shape above, per literal
its rank and its run's width with no run symbols (in practice the Huffman decoder emitting
collapsed `(rank, width)` pairs in place of RUNA/RUNB symbols). `SCa0t` keeps the token read: it
streams the whole token array (`u16` symbols), counting its run symbols, and refuses the shape if
the count differs. So `SCa0 - SCa0t` prices the bitmap construction and width arithmetic with the
tokens still read, and `SCa0t - SCa0s` the token read itself. `SCa0t`'s token pass is a separate
compiler-vectorised AVX2 counting loop, not fused into the consumer, so it is an upper bound on
what reading the tokens costs a fused consumer that has the widths for free.

**Kernel fairness.** The shape consumer's AVX2 kernel (`shape_avx2`) is `front_avx2`'s second
pass with the literal-bitmap seek and the `one`-bitmap width arithmetic replaced by reading the next
entry: the same register-resident `(f0, f1)` list, the same `STEPS` shuffles and `second()`
for ranks past 32, the same record writes and slack accounting, and the same `per` pass that the
`ideal-mtf` build adds to `front_avx2`. Records, counts, per-byte records and rows equal
`front`'s on every block (checked outside the clock on every recorded block, both kernels; a
block that fails is counted and voids the run). Same kernel class as the real front; no scalar
consumer is compared with the AVX2 front.

The steps are not a clean division of 19.72 ms: each replay changes what is read and written
(`SCMa0` writes no records and reads the 2-byte records once more in admission and in refused
blocks' fallback; the shape arms write the records and read the shape). Memory-controller bytes
are reported beside wall for every arm and every step.

## Prior attempts and what changes

- The **real-MTF run** (`mreal`) priced the whole stage; this run splits it.
- `rle2-bitmap-huff-scanner` (2 December; `V4a`/`V4b`, `front_avx2_dense`): supplying the
  front's literal/one bitmaps cut MTF `D1mr` by 78.5% and saved about 1.0 ms at 1T on a VM, but a
  scalar Huffman building them cost 18-19 ms more in the scanner. That was a paid producer at one
  thread; this is an oracle at eight workers with scanning ideal, where the MTF/RLE2 stage is the
  binding one, asking what the information is worth before any producer is built.
- `rle2-collapsed-huff-mtf-compose` (3 December): a safe scalar collapsed-RLE2 Huffman plus scalar
  MTF lost to the AVX2 front (Ir-vs-Bcm floor). Its lesson is kernel class: the consumer here is
  the AVX2 front's own kernel.
- The MTF rows of `frontier/dead-ends.tsv` (the `mtf-fold` family, #1132, and the
  `front_avx2` micro-ablations) fused the MTF loop into construction or re-tuned it. This run does
  not fuse loops: it changes what crosses the boundary (rank and width in place of tokens; byte and
  width in place of rank and width).

## Implementation

`src/main.rs` is the real-MTF child (`../oracle-crossing-composition/mreal/src/main.rs` at
`d8425ffa`) with two arms added; it records the shape store beside the S, C, M and R stores in the
untimed record pass and asserts it exact and complete. `physical.py` is the real-MTF scorer with
these arms, seed 20261210 and the rule below. Root crate changes (branch only, feature
`ideal-mtf-shape`, never on a production path): `src/runs/shape.rs` (the shape and its two
kernels), `src/ideal/shape.rs` (the store, record check and replay), the hook in
`src/lib.rs::decode_owned`, and the test `runs::tests::miri_shape_consumer_equals_front`
(12,000 synthetic blocks around the record cap, long runs, mid-block and missing end-of-block
symbols, both kernels, with and without the token read; Miri passes it on both kernels).

New unsafe code: `shape_avx2` (a copy of `front_avx2`'s second pass; its safety argument is that
function's, with the reservation `lits + slack + 3`) and the guarded dispatch to it and to the
AVX2 counting loop. B5's independent adversarial review is outstanding; the code is research-only
and never reaches a production path.

VM smoke at the registering head (2 vCPU, smoke corpus, Rust 1.99.1, no `perf`; not evidence of
time): see `smoke.txt`.

## Frozen contract

As the real-MTF run's: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`,
clean checkout at the ready pin; Wikidata x4 (838,800,784 B out) against libbzip2; each child one
fresh process, `BzReader::parallel(data, 10)` unpinned (8 lazy workers), record pass, timed decode
into a sink, hashed check pass; memory-controller bytes around the timed decode with per-child idle
correction. 12 complete paired rounds of the five arms, arm order from
`random.Random(20261210 + round)`, per-child timeout 180 s. One attempt; measurement cap 1,800 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the real-MTF run (incomplete or duplicated grid, failed child, output differing from
libbzip2, plan differing, supplied walk information missing, a replay falling back, construction
not ideal, a copy-free arm copying scratch bytes or `SC` not copying a positive count, a median
package temperature more than 5 °C from `SC`'s or one unreadable outside smoke), and also if any
arm's shape record was inexact, a shape arm did not consume a shape on every recorded run-route
block (missing or refused), a non-shape arm consumed one, or the real/replayed MTF/RLE2 counts
differ from the arm's input. Missing or multiplexed memory-controller readings leave bytes
unmeasured, not void.

**Primary** (`SCa0s` against `SCa0`, paired wall ratio and 95% interval): **SHAPE-BUYS-MOST** if
the interval lies below 1 and the paired mean saving is at least half of the paired mean
`SCa0 - SCMa0`; **SHAPE-BUYS-TIME** if the interval lies below 1 otherwise;
**SHAPE-COSTS-TIME** if it lies above 1; **SHAPE-UNRESOLVED** otherwise.

**Steps**, each a paired ratio (lower arm over higher) with **SAVES** / **COSTS** / **UNRESOLVED**
by the same interval test, and its paired mean saving in ms and as a share of the paired mean
`SCa0 - SCMa0` (the three telescope to it): `widths` (`SCa0` to `SCa0t`), `tokens` (`SCa0t` to
`SCa0s`), `labels_and_records` (`SCa0s` to `SCMa0`). Memory-controller byte savings for each.
Reported beside: whether `SCa0s` crosses 83.88 ms (the real-MTF run's crossing rule), and the
`SCa0` and `SCMa0` replications.

**What each result points to** (fixed now): if the shape buys most, the 19.72 ms lives in the
token-to-width boundary, and the retention audit (#2609) names where widths first exist (the
Huffman decoder's run symbols) as the producer to question; if it buys little and
`labels_and_records` holds most of it, nothing is to be moved into the serial scanner on the
strength of the 19.72 ms, and the next test is that boundary with a real producer and a real
consumer, buffered against direct.

## Running it

Workstation: `just submit bench-mtf-rle2-handoff-split` at the ready pin. Local smoke:
`python3 research/composition-probes/mtf-rle2-handoff-split/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/mtf-rle2-handoff-split/test_physical.py`;
`cargo test --release --features ideal-mtf-shape,scan-oracle --lib miri_shape_consumer`.

**Owner's standing instruction (7 December 01:53, decoder-composition lead 6a):** the frozen i9
recipe is ready-tagged as soon as it is registered and queued, without waiting for CI; the run is
void if Test or Miri later fails on that pin. Exactness, the VM smoke and the scorer tests come
first.
