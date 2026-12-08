# register-lean-wide-lanes: registration (frozen before any held-out timing)

Investigation `decoder-composition--register-lean-wide-lanes`, mechanism
`broadword-packed-lane-state`. Diagnostic on one cloud VM; decides nothing in production and
edits nothing under `src/`.

## Question

The latency model in
`docs/journal/2026-12-05-algebra-of-computational-structures/residual-open-work-and-the-speed-budget.md`
is R = p q b / l. The sort-gather prescreen
(`frontier/atlas/products/2026-12-07-sort-gather-vs-chase-prescreen.md`) found that on an
Open-sized map the binding quantity is loads in flight (q), not total work. Raising q lowers the
bytes per dependent load (b) that 10 GB/s needs in proportion: at q = 3.15 the half-budget
requirement is 9.52 B; the same budget at q = 4.5 needs 6.7 B, below Open's 7.72.

Earlier attempts to widen the shipped four-lane walk stopped on register pressure: K = 6/8/10
coupled lanes regressed from 15-GPR spilling (w4-v3 probe, dead-ends row 35), and K = 6/8
without prefetch regressed +3.7..+5.6% (forward-lanes-mlp-and-prefetch, row 65). Two changes are
tested here:

- **Q1, broadword lane state.** Does packing each lane's row link and slab offset into one u64
  (`off << 32 | j`) make wider lanes cheaper than the shipped split arrays?
- **Q2, wider lanes on a contiguous slab arena.** With every lane's slab in one
  `[[u8; 4096]; 8]` arena (lane i at a constant offset, no per-lane slab pointer), do K = 6 or
  8 lanes cut nanoseconds per Open visit against the shipped K = 4 walk, with emission, the
  chunk permutation and the tail stitch all charged?

Closest prior: forward-lanes-mlp-and-prefetch (K = 8 plus an `edges[next]` prefetch won the
isolated walk by 11-18% but lost inside the whole decoder on a 2-vCPU VM). What changed: no
prefetch and no new loads; lane slabs contiguous; lane state optionally packed; anchors scaled
with lanes (A = 4K) or kept at 16.

## Material

Open maps built by the shipped-equivalent constructor copied from
`research/composition-probes/iterated-open-contraction` at `3d7edebb` (`src/open1.rs`,
`src/open2.rs`, `src/corpora.rs`, unmodified), limit 16. Canonical `wikidata.bz2` rebuilt from
`origin/bench-data` windows (SHA-256 `82f65ace…`). Training: the first 117 Open-admitted blocks;
held-out: the last 116.

## Arms

- `C0_shipped_k4a16`: `open1::walk_perm`, the replica of `src/open/lanes.rs` (K = 4, A = 16,
  boxed per-lane slabs).
- `S{k}_a{a}`: split state (shipped loop body), contiguous arena, K lanes, A anchors.
- `P{k}_a{a}`: packed u64 state, otherwise identical.
- (k, a) in (4, 16), (6, 24), (8, 32), (8, 16).

## Exactness (done before timing)

Every arm's output SHA-256 equals libbzip2-equivalent `OpenCells` output on all 431 Wikidata
blocks and the five guard corpora (4,023 checks; `data/exact.txt`); anchor tags are cleared after
every walk. The fast path engages on every Open-admitted block for every W arm.

## Development (training blocks only; `data/dev_train117_T*.tsv`)

Packed state was slower than split state at every K in both cells. S8_a16 was the best wide arm
at T4 (0.908 [0.850, 0.970] vs C0) and close to the best at T1 (0.879 [0.744, 1.038]). S4_a16
was not faster than C0, so the contiguous arena alone does not explain any gain.
Static spill counts (`data/spills.tsv`) show packing does not reduce stack traffic at K = 8
(236 against 238 rsp-relative operations).

**Candidate fixed from training: S8_a16.** Packed comparison fixed: P8_a32 against S8_a32.

## Held-out confirmation (frozen)

Binary as committed with this file. Cells: T1, one thread pinned to CPU 1, 21 rounds; T4, four
unpinned threads each walking its own copy of the 116 maps behind a barrier, 11 rounds. Each
round runs every arm once over all 116 blocks, arms in a rotated order. Statistic: per arm,
median ns per Open visit; paired by (round, thread) against C0 (or against S8_a32 for Q1), the
geometric mean ratio and its 95% t-interval.

- **Validity.** Every W arm takes the fast path on 116/116 blocks (census). A cell whose arm
  spread (slowest over fastest sample) exceeds 3.0 is VOID for that arm. No re-run to chase a
  reading; one attempt.
- **Q1 rule.** Packing helps if P8_a32/S8_a32 has CI upper bound < 1.00 in both cells; hurts
  if the CI lower bound > 1.00 in either cell; otherwise inconclusive.
- **Q2 rule.** VM PASS if S8_a16/C0 has geometric mean <= 0.94 and CI upper bound < 1.00 in
  both cells. Otherwise STOP for this mechanism on this VM.
- **Predictions (scored, deciding nothing).** Q1: hurts or inconclusive. Q2: S8_a16/C0 in
  [0.85, 0.95] at T4.
- **What a PASS licenses.** Only a registration of an i9 transfer screen (the i9's 256 KiB L2
  does not hold a 0.53 MB map, this VM's 2 MiB L2 does; the lane gain is expected to be larger
  in the L3 regime, which is a reason to measure, not a measurement). No production edit.

## Caveats

- Wall time (`Instant`) on a shared 4-vCPU VM; paired ratios carry the noise in their
  intervals.
- Walk plus assembly only; construction, RLE1, CRC and delivery are identical across arms and
  excluded.
- The maps on this VM are L2-resident; on the i9 they are L3-resident.
