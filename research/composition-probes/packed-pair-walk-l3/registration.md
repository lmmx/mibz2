# Registration: selective broadword pair doubling of Open's retained map

**Investigation:** `decoder-composition--packed-pair-walk-l3` (mechanism
`selective-broadword-pair-doubling`), acquired 2026-12-08 01:02Z. Base `origin/master` `ba1c8b6`.
Draws on `research/composition-probes/iterated-open-contraction` at `408fba1c` (its `corpora.rs`,
`open1.rs` and `open2.rs` are copied unmodified, SHA-256 `7c976c05…`, `b120aa05…`, `288910be…`).
Frozen before any timing or census data was read.

## Question

The inverse-BWT chase must deliver about 9.5 output bytes per dependent load at half the worker
budget for 10 GB/s, against Open's ~7.7 (`docs/journal/2026-12-05-algebra-of-computational-structures/residual-open-work-and-the-speed-budget.md` §5).
About 63% of Open's visits on held-out Wikidata are thin-run visits at ~2.09 B/visit
(`research/composition-probes/open-selective-contraction/RESULTS.md`). Pair doubling,
`J'(j) = J(J(j))` with the two words joined, raises bytes per dependent load directly.

Closest prior attempt: **word-capped labelled doubling O2** (frontier/dead-ends.tsv;
`docs/journal/2026-11-24-algorithm-level/computational-permutation-structure/results.md`): every row
doubled with 12-byte joined words in 16-byte records, measured on an L2-resident VM. A round cost
4.9-5.8 ns/row, about one 4-lane visit, and the 16-byte format alone (J_0) made the walk 1.9x slower.
Its stated break-even is about 0.6 ns per row per round.

What changes here:

1. **Format.** 8-byte self-contained records (`u64`): link (20 bits), word length (3 bits), anchor
   tag (1 bit) and up to 5 word bytes inline in the upper 40 bits; longer words keep an indirect
   code into the existing dictionary. Joining is broadword (`p_j | p_s << 8 len_j`), no byte copies.
2. **Selectivity.** Only rows whose joined word still fits in 5 bytes, and whose successor is not an
   anchor, are doubled; all other rows keep `J`. This is aimed at the thin-run residual.
3. **Regime.** The sort-gather prescreen (`frontier/atlas/products/2026-12-07-sort-gather-vs-chase-prescreen.md`)
   found the 4-lane chase lane-limited once the map leaves the inner cache (K=4 to K=256 gains
   2.75x at 262,144 rows), while an independent gather keeps its memory-level parallelism. O2 was
   measured only where the whole map was L2-resident and the chase was not lane-limited. On the i9
   (256 KiB L2) Open's maps are L3-resident. This VM has 2 MiB L2 per core, so an **L3-regime arm**
   splices `k = 8` consecutive blocks' retained single cycles into one cycle (exact: the walk emits
   the concatenation of the blocks' outputs), giving maps of roughly 0.9M rows (7 MiB of 8-byte
   records, 3.7 MiB of shipped 4-byte edges), beyond L2.

## Arms (all exact, `#![forbid(unsafe_code)]`)

- `ctrl4`: the copied shipped-speed 4-lane bounded-slab walk (`open1::walk_perm`) on `LabelledPerm`.
- `P0`: the same walk architecture on packed 8-byte records, no doubling (format cost).
- `D1`, `D2`: packed records after one or two selective doubling rounds.
- Build stages are timed separately: `pack` (LabelledPerm → u64 records, with anchor tags) and
  each doubling round. **Paid** arm time = pack + rounds + walk. **Oracle** arm time = walk only.

Construction of `LabelledPerm` (Open itself) is common to all arms and excluded.

## Exactness (gate 0)

Every arm's output equals `ctrl4`'s and the block's recorded `OpenCells` SHA-256 on every
Open-admitted Wikidata block (233), and the spliced maps equal the concatenation of their blocks.
Unit tests: exhaustive small single-cycle labelled maps (m <= 7, all heads, random word lengths 1..8
including indirect words) for one and two rounds. Any mismatch voids every timing.

## Data and split

Canonical `wikidata.bz2` (SHA-256 `82f65ace…`), 233 Open blocks: development on train
`[0..117)`, verdict once on held-out `[117..233)`. L2 regime: per-block maps. L3 regime: held-out
blocks in consecutive groups of 8 single-cycle, `lanes_fits` blocks (14 groups; remainder dropped).

## Timing

Wall clock (`Instant`) on one thread pinned with `taskset -c 1`; each cell `R = 9` rounds, arms
rotated within a round; a cell is VALID when `ctrl4` max/min <= 1.25, otherwise retried once, VOID
if still above. Report medians, per-row and per-visit ns, and bytes per visit.

## Decision rule (L3 regime, held-out, frozen)

Let `C` = median `ctrl4`, `O` = best oracle walk among `D1`, `D2`, `P` = best paid among `P0`,
`D1`, `D2`.

- `PAYS-L3` if `P <= 0.95 C` (paid doubling beats the shipped format by 5%).
- `BUILD-DOMINATES` if `O <= 0.95 C` but `P > 0.95 C` (a ceiling exists but the separate pass eats
  it; report the break-even ns/row the build must reach and the measured one).
- `NO-CEILING` if `O > 0.95 C` (bytes per dependent load raised this way does not speed the chase
  even for free).

The L2 regime is reported as a diagnostic (direct comparison with O2), not a verdict. This VM is not
the i9: a `PAYS-L3` or `BUILD-DOMINATES` result is a reason to register an i9 recipe, not a decoder
price.

## Budget

3 hours of session time including build, census and both regimes; no workstation queue use; no
`src/`, root `Cargo.toml` or `frontier/atlas/catalog.json` edits.

## Amendment 1 (before any timing; after the train census and exactness run)

The frozen `k = 8` grouping cannot hold: eight Open maps reach 1.41M rows, past the 20-bit link,
and the spliced dictionaries (2,100-3,400 words) do not fit beside 20-bit links in shipped narrow
edges, so `ctrl4` would fall back to its reference walk. The L3-regime unit is now a greedy run of
consecutive single-cycle blocks whose spliced map stays below 2^20 rows with codes that still fit
narrow edges (identical words across blocks share one code), kept when it has at least 2^19 rows.
Train gives 8 units (542k-718k rows; shipped edges 2.2-2.9 MB against this VM's 2 MiB L2), held-out
3 units. Everything else, including the decision rule, is unchanged. Exactness passed before any
timing: 233/233 blocks x 4 packed arms equal `ctrl4` and the recorded SHA-256, and every spliced
unit (8 train, 3 held-out) equals the concatenation of its blocks for `ctrl4`, `P0`, `D1`, `D2`
(`data/exact.txt`).

## Amendment 2: fused arms (development, train only)

Added before any held-out data: `F1` (one fused pass from shipped narrow edges: gather the
successor's edge, pack and join) and `F2` (`F1` plus one doubling round), and branch-free `pack`
(per-code table) and `double`. `P` in the decision rule ranges over `P0, D1, D2, F1, F2`. Exactness
re-run: 1,398 packed and fused checks on 233 blocks, all spliced units (`data/exact.txt`).

## Attempt 2 (registered before any timing of it): pair codes in shipped 4-byte edges

Train timing of attempt 1 (`data/train_l2_v2.txt`, `data/train_l3_v2.txt`) shows the 8-byte
record itself is the obstruction: `P0`, the same visits in the packed format, walks 1.14x (L2) and
1.63x (L3) slower than `ctrl4`, so even `D2`'s free 2.6x bytes per load buys only 0.62-0.66x. The
train census (`data/pairs_train.tsv`) finds 3,273 distinct joinable (code, successor code) pairs per
block on average, at most 6,025, beside ~1,014 words: every block's pair dictionary fits the 14
code bits that shipped narrow edges leave beside 17-bit links.

**Q arms.** One round writes new shipped narrow edges (`link | code << bits`, 4 bytes) in which a
row whose word and successor's word are both inline, whose joined length is at most 16, and whose
successor is not an anchor, links to `J(J(j))` with a **pair code**: a new dictionary entry holding
the joined word, interned by a small open-addressing table keyed on the two codes. A pair that
would overflow the code field keeps `J`. The consumer is the unchanged shipped-speed walk
(`open1::walk_perm`). `Q1` = one round, `Q2` = two rounds (pairs of pairs within 16 bytes).
Paid = round(s) + walk; oracle = walk only.

Exactness gate as before (233 blocks, all spliced units, exhaustive small maps in unit tests).
Timing protocol, regimes and split unchanged. Decision rule for attempt 2, on the held-out L3
cells, with `C` = median `ctrl4`, `O2` = best oracle walk of `Q1`, `Q2`, `P2` = best paid of `Q1`,
`Q2`: `PAYS-L3` if `P2 <= 0.95 C`; `BUILD-DOMINATES` if `O2 <= 0.95 C < P2`; `NO-CEILING` if
`O2 > 0.95 C`. Attempt 1's verdict is judged on the same held-out run by its own rule. Train is used
for development of `Q` only until the held-out run, which is made once with all arms.

## Amendment 3 (before the held-out run): warm maps and development arms

Train development showed the walk timing depended on which pass last touched the map: a paid arm's
build pass left its records cached while `ctrl4` walked a map last touched blocks earlier, flattering
every oracle (e.g. `Q2` walking faster than `Q1` on identical visits). In production the walk
follows the construction that has just written its edges, so every timed walk is now preceded by an
untimed sequential read of its records (`warm`), for every arm alike. Development arms kept as
diagnostics, outside both decision rules: `S1`, `S2` (pair codes through a branch-free per-code
slot table with at most 8 successor pairs per first code). `Q1`/`Q2` now gather all successor edges
in a first phase and intern in a second, with non-joinable rows probing a pre-inserted sentinel
(same output; `cargo test` and `exact` re-run). Train results under this protocol are
`data/train_l2_v4.txt` and `data/train_l3_v4.txt`; the round-cost floor diagnostic (gather 0.9-1.2
ns/row, the round's arithmetic without interning 3.0 ns/row, interning 5.2-5.5 ns/row) is
`data/floor_train.txt`.

Known limit, stated before held-out data: in the spliced L3 units links take 20 bits, leaving
`(2^31 - 1) >> 20 = 2,047` codes, which the units' own words (1,500-2,000) nearly exhaust, so the
`Q` arms are code-starved there and the attempt-2 L3 verdict tests a starved variant. Per-block
code space (17-bit links, 16,383 codes) is what an i9 block would have; the L2 cells report it.
