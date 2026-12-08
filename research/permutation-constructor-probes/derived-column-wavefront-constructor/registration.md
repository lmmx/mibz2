# Registration: a run-space wavefront constructor for the derived column

Frozen on 6 December 2026 on `origin/master` `b0f25f8c543cd4aae4b435812d11d9f49e2ecf2c`, before any
Wikidata census or timing. Claim: `permutation-constructor-golf--derived-column-wavefront-constructor`
(mechanism `derived-column-fband-wavefront-constructor`). Only synthetic and guard exactness had
been run when this was frozen.

Premises (read, not re-derived):
- [`2026-12-06-derived-column-rle-constructor.md`](../../../frontier/atlas/constructors/2026-12-06-derived-column-rle-constructor.md)
  and its `dead-ends.tsv` row: `v4d`'s surviving bands are exactly the derived column's runs;
  writing `derived_select_rle_u8` from them is exact but `0.95–1.04×` `v4d` and `2.46–2.84×`
  four-lane Open (all cells VOID on a 4-vCPU VM); elimination (~70% of `C`) is the cost; "a rescue
  must obtain `L_D`'s runs without eliminating the `n − m` non-anchor rows".
- #2561 (`research/permutation-product-probes/bwt-direct-return-boundaries/`, Theorem 4, Q4):
  `L_D` run boundaries are the first hits of `A`'s interior by `Λ⁻¹` from L-run boundaries;
  width-1 F-band extinction kills `86.33%` of non-hitting seeds at step 0; the survivors make
  `13.56M` pair moves grouped into `1.77M` `(step, F-band)` activations; open costs: per-seed pair
  updates, derived-code assignment, `23.59M` fused (`34.52M` unshared) residual word spelling.
- #2568 (`research/permutation-product-probes/depth-one-routing-acquisition/`, Q5): single-letter
  factoring `L → C → W` with `C = I(w[0])` saves `0.8225×` in band-hop steps at `K = 1` but
  `0.9467×` in substitution steps, its literal row-walk restriction loses (`1.38–1.96×`), and
  multi-context factoring pays only from `K ≥ 2` contexts.

## Question

On `A = I(top_3gram) ∪ {orig_ptr}` and the 116 held-out Wikidata blocks: does a constructor that
obtains the derived column in run space — #2561's `Λ⁻¹` wavefront for the run boundaries, then one
return-word walk per derived run — and writes the same `derived_select_rle_u8` + dictionary as
`v4e_bands_rle_u8`, with every cost charged, (a) strictly beat `v4d_endpoint_direct7` and (b) reach
paid break-even with four-lane Open, on the workstation?

## The arm: `w5_wavefront_rle_u8` (all phases inside paid `C`)

1. **Discovery:** `v4d`'s `discover_top_3gram_bnb` unchanged (L-runs, bucket starts, `l3`, `r3`).
2. **Run-space tables, `O(r + n/64)`:** each L-run's F-start `t[j]`; F-bands in row order
   (`fs`, `fu`) by a counting sort on the run byte; two 64-row directories (`dir_f` over F-band
   starts, `dir_l` over L-run starts). No `n`-entry table is built.
3. **Boundary wavefront (#2561 M3 + M1):** seeds are every L-run start gap (an LF pair splits
   there) and the `≤ 4` gaps that touch `A` without lying inside it (`l3`, `r3`, `orig_ptr`,
   `orig_ptr + 1`). Step 0: a seed inside `A` is a boundary; a seed on an F-band cut dies (width-1
   extinction); otherwise it moves by `Λ⁻¹` (FL on the gap, `fu[m] + (y − fs[m])`). Later rounds,
   synchronous over a dense live array: inside `A` → boundary; touching `A` → stop (that gap is
   its own seed); on an F-band cut → dies; else move. Boundaries become anchor indices, plus
   cuts around the `orig_ptr` anchor when it lies outside `I`; sorted and deduplicated.
4. **Spelling and code assignment:** for each derived run, one LF walk (`dir_l` lookups, 8
   interleaved lanes) from its first destination anchor back to the source anchor; the reversed
   bytes are the forward return word, interned (FNV open addressing, the `v0` table) into the
   dictionary that `E` reads.
5. **Emission tables:** bands sorted by source; primary-row rule and `derived_select_rle_u8`
   (`off_run`, block bases, `(code << 16) | delta`) written by `v4e`'s code path, unchanged.

`E` is `consume_rle_u8`, the same consumer as `v4e`.

**Factoring (#2568), excluded from the priced arms before data.** At `K = 1` the factored route is
a band-elimination route (`v4d`'s family): in run space the wavefront already stops at `A`'s first
hits independently of `C`, and every return word must still be spelled through its non-`C` rows,
which is #2568's losing literal restriction (`1.38×`). Multi-context factoring needs `K ≥ 2`
contexts and so a different product. This registration prices single-context only; a `K ≥ 2`
derived-column family is a separate question.

## Arms timed

`ctrl_open_fwd_4lane` (control), `v4d_endpoint_direct7` (frozen code), `w5_wavefront_rle_u8`;
command `bench5` of this crate (a copy of `derived-column-rle-constructor`'s crate at the base pin
plus `src/wave.rs`, `exact5`, `bench5`; every other line unchanged).

## Stage 1: exactness before any timing

`exact5`: `w5` must decline exactly when `v4e` declines; otherwise decode byte-identical to
`mibz2::bwt::walk`, with `off_run` and the band count (after `push_piece` merging) identical to
`v4e`'s, on the 15 routing fixtures, the 14-block synthetic suite, the guard corpora and all 233
admitted Wikidata blocks (train and held-out). Any failure stops timing; the failure is the result.
Census (held-out, descriptive): seeds, step-0 hits and deaths, moves, rounds, touch stops,
boundaries, bands, spelling steps, distinct words and dictionary bytes, reconciled with #2561's
`13.56M` moves and `741,283` boundaries (differences from the touching seeds and the `orig_ptr`
handling are to be accounted for, not assumed).

## Stage 2: timing

- **Decisive cells: the workstation (i9-10900K).** Recipe `bench-derived-wavefront` at the ready
  pin: corpus `wikidata.bz2` rebuilt by `bench/wikidata.py` (SHA-256 must be
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), `exact5` first (abort on
  failure), then `bench5` on the held-out split, pinned to one core (`taskset -c 2`), 7 repeats,
  `WARM` and `EVICT64`, baseline x86-64 and `-C target-cpu=native`, each build run twice (run 1;
  run 2 is the registered retry). Arms interleaved with rotating order, as in `bench4e`.
- **Local VM cells (this container):** the same protocol, descriptive only; they decide nothing.
- **Quantity:** per-repeat `C+E` summed over the 116 blocks.
- **Validity:** a cell is valid when `ctrl_open_fwd_4lane`'s `C+E` `max/min ≤ 1.25`. Run 1 is used
  when valid; otherwise run 2; otherwise the cell is `VOID`.

## Decision rule (frozen)

Over the four workstation cells (baseline/native × `WARM`/`EVICT64`), with at least two valid:
- **(a) RECORD:** in every valid cell, `w5` median `C+E` `<` `v4d` median `C+E`, with at least
  5 of 7 paired repeats lower.
- **(b) OPEN PARITY:** in every valid cell, `w5` median `C+E ≤ 1.00×` `ctrl_open_fwd_4lane`'s.

Verdicts: **PASS** = (a) and (b). **RECORD** = (a) without (b): a new comparable constructor
record with Open parity refuted for this mechanism (receipt + `dead-ends.tsv` row on the parity
question). **STOP** = not (a): receipt + `dead-ends.tsv` row. Fewer than two valid cells:
**UNDECIDED**, one further attempt at the same pin, then STOP-UNDECIDED.

Reported, not gated: phase split (`discover`, run-space tables, wavefront, spelling+interning,
emission tables, `E`), routing and dictionary bytes, peak scratch, `w5/v4d` and `w5/Open` ratios.

## Pre-data expectation (for calibration, not a gate)

Operation model: `~7.5M` seed lookups (mostly sequential), `~13.6M` wavefront moves and `~35M`
spelling steps, each a directory lookup in `O(r)`-sized arrays; no `n`-sized table and no
elimination. Expected roughly `0.5–0.7×` `v4d` and `1.2–1.6×` Open: a likely RECORD and a likely
parity failure, with spelling the dominant term.

## Budget

Eight active hours from the claim; one workstation attempt (a second only under UNDECIDED or a
machine/harness failure that produced no cells). No production code, no catalogue import, no
spending.
