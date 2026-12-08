# Registration: pricing fusion with the RLE2 pass (derived-BWT campaign lead 0b)

Frozen before any data. Investigation `permutation-constructor-golf--rle2-fusion-marginal-price`,
mechanism `rle2-run-emission-marginal-price`, base `origin/master` `42b7c1b87f6b598394afb8b30cf39019c29fd55d`.

## Question

Lead 0b of `docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md`
asks for the marginal cost of emitting derived-column run data, or output fragments, from the
existing RLE2 pass, before anyone builds a fused consumer. This take answers the part that can be
measured without a new constructor, and states the rest on paper:

1. **Measured.** On current master, what does the shipped decoder pay to obtain the runs of the last
   column `L` directly from the RLE2/MTF symbols (`mibz2::runs::front`, records cut at 127 rows),
   against producing `L` itself (`mibz2::mtf::mtf`, the scanner's column output), and against
   producing `L` and then scanning it for its maximal runs (post-hoc emission)?
2. **Census.** For each block: `n`, maximal `L`-runs `r`, records, literal (non-zero MTF) symbols,
   runs of length 1, and `takes_runs` (the shipped route decision). Aggregates are compared with
   the published held-out figures: Open's 13.53M edges and `r_D = 741,399` derived-column runs on
   `A = I(top_3gram) ∪ {orig_ptr}`.
3. **Paper pre-screen (lead 0's rule).** Which inputs of a derived-column constructor can fusion
   with RLE2 supply without traversal, and what remains, in work and traffic against Open's edges?

## Contract and exactness

- `front`'s records, expanded, must equal `mtf`'s `L` byte for byte on every block (a block whose
  check fails voids the timing of that block and is reported).
- The maximal runs computed from `L` must equal the records merged across 127-row cuts.
- Literal symbols + 1 (the block's first run) must equal `r` on every block whose byte table has
  distinct bytes (a structural identity: MTF index 0 is coded only by RUNA/RUNB, so a literal always
  changes the byte). Any exception is reported, not repaired.

## Corpus and population

`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`,
rebuilt from `origin/bench-data` `a0692452` with `bench/wikidata.py`; all 431 blocks. Nothing is
fitted or selected, so no train/held-out split is needed; per-route subsets (`takes_runs` true or
false) are reported separately.

## Arms and timing

Per block, warm (each arm run once untimed first), single thread pinned with `taskset -c 0`, both
built in one release binary with `opt-level=3`, `codegen-units=1`, `lto="thin"`, default x86-64
target, `Kernels::detect()` (the production kernels, AVX2 where present):

- `mtf`: `mibz2::mtf::mtf(b, ll, counts, k)`.
- `front`: `mibz2::runs::front(b, runs, k)`.
- `mtf_scan`: `mtf` followed by one pass over `L` writing maximal run records `(byte, length)`
  into a reused `Vec<u32>`.

Seven repeats; within each repeat the arm order rotates per block (ABC, BCA, CAB). Statistic: per
arm, total over all blocks of the per-block median-of-7 nanoseconds; ratios `front/mtf` and
`mtf_scan/mtf`, overall and per route. A paired per-repeat ratio range (min..max over repeats of
the whole-corpus totals) is reported as spread.

**Validity.** A cell is valid if the per-repeat corpus totals of `mtf` vary by at most 1.25x
(max/min); otherwise it is reported VOID with its numbers.

## Decision rule (frozen)

- **FUSION-CHEAP** if `front/mtf <= 1.00` overall in a valid cell: run data for `L` costs nothing
  beyond the scanner and needs no new mechanism; lead 0b's open part is then wholly the
  derived-column step (what fusion cannot supply), stated on paper.
- **FUSION-PRICED** if `1.00 < front/mtf <= 1.25`: report the marginal ns per row and per run.
- **FUSION-COSTLY** if `> 1.25`.

This is a local VM diagnostic, not i9 evidence, and decides no production change. No `src/`, root
`Cargo.*`, queue or catalogue edit.

## Budget

One active hour of implementation and measurement; at most one repair of the harness (exactness
bugs) without changing arms or rule.

## Prior attempts

- `docs/journal/2026-11-10-run-front-production.md` (#313/#312): the Pathfinder's local measurement
  of the front against `mtf::mtf` at 0.409 (0.173 against 0.423 ns a row), on code of 10
  November. This take re-measures on current master (0.5.24 and later), where both kernels and
  the scanner have changed, and adds the post-hoc arm and the per-route split.
- `frontier/atlas/constructors/2026-12-06-derived-column-rle-constructor.md` (STOP): `L_D`'s runs
  come out of endpoint induction, with elimination about 70% of `C`; "a cheaper constructor has to
  obtain `L_D`'s runs without eliminating the n − m non-anchor rows". The paper part says whether
  fusion with RLE2 can be that constructor.
