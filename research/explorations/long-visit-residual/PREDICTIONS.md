# Pre-registration — why does a LONG visit cost 14.1 ns when its copy is priced at 1.7 ns?

Frozen **before any timing, callgrind or cachegrind run of the production kernels in this directory**.
What exists at freeze time: `refit_m3.py` / `refit2.py` / `features.py` (a re-analysis of the *already
published* i9 m3 per-block times; exploratory, run before this file, so its numbers are **not**
predictions and are reported separately as "post-hoc refit"), and the capture hooks in
`setup_worktree.py`. No kernel has been timed.

## 0. What the unit is (from reading, not measuring)

`atlas_primitives.word_copy_long_exit` = 15.67 ns 1T / 14.11 ns 10T is the **LONG coefficient of a
3-term OLS** (`ols_3term_min`) over 233 per-block *settled-walk* times (`distillate time`, m3, pin
`9a5bb2f5`, 2026-12-18, i.e. **before** P6/PB6 were adopted). Regressors: retained rows `m`, LONG
words, RLE1 runs; `n` is constant (899,809..900,000). It prices the *old* default kernel: chunk loop
exit on `ChunkHit::Long`, `long_word`, bound checks, `copy_long_slice` → libc `memmove` dispatch,
chunk-loop re-entry. Production `decode_parallel` (0.5.35 default = `worker-kernel-stack` ⊃
`spell-inline-long`) runs `spell_program_page → spell_codes_fast` (P6/PB6: 1× loop, in-loop
`copy_long_avx2_bl64`, no exit). So the unit and the shipped kernel are different code.

## 1. Experiment (VM, no PMU; all kernels are the production code in an origin/master worktree)

Input: the real `Program` of every one of the 233 Open Wikidata blocks (capture hook identical to
`bench/kernel_bench/dumps.py`): page tape, segments, `slots`, `widths`, `long`. Kernel:
`spell_program_page` (build A, default features) and the pre-P6 `Program::spell` route (build B,
`--no-default-features`). Timing: min of 21 reps per block, summed; destination reused (**warm**)
unless stated; **fresh** = new `mmap` per rep with first touch inside the timed region.

Streams built by editing only the *code tape* (slots/widths/long untouched):

| id | stream | isolates |
|---|---|---|
| `real` | production order | everything |
| `short` | LONG codes deleted | per short-code cost, excess 16 B stores, dst chain |
| `long` | short codes deleted | isolated LONG visit: loads + copy, branch fully predictable |
| `sorted` | within each page shorts first then LONGs | same multiset of loads/stores, branch made predictable |
| `hot` | `real`, every LONG's `(start,end)` rewritten to a prefix of the tape (same length) | tape/source locality (dependent source load) |
| `exact` (copy kernel) | LONG copy with `len` clamped to 16 B | copy bytes vs per-visit fixed work |
| `cold` | `real` after a 64 MB sweep | source/slot/width cold-cache bound |

Derived, per LONG visit (L = 1,708,051 visits over all blocks):
`M = (T_real − T_short)/L` (marginal visit, the thing the OLS tries to measure);
`C = T_long/L` (isolated visit); `I = M − C` (interaction: mispredict, overlap loss);
`B = (T_real − T_sorted)/L` (branch share); `S = (T_real − T_hot)/L` (tape share);
`Y = (T_real − T_exact)/L` (bytes share).

## 2. Predictions (each can fail; thresholds are what I would call a miss)

Notation: `t_s` = per-short-code time on the same machine (the portable unit; i9 ledger 0.52 ns).

- **P1** `M / t_s` in **[18, 35]** on the VM warm (the i9 ledger ratio is 27). Miss: outside [12, 45].
- **P2** `C / M ≤ 0.45`: the isolated LONG visit (no unpredictable branch) costs under half the marginal
  visit; the rest, `I`, is interaction. Miss: `C/M > 0.6`.
- **P3** `B / M ≥ 0.35`: at least a third of the marginal visit disappears when the same loads and stores
  are made branch-predictable. Miss: `B/M < 0.2`.
- **P4** `S / M ≤ 0.10` on the VM (tape L2-resident, off the critical path) and the **cold** run adds at
  least **1.0 ns per visit** (`cold`−`real`) — i.e. tape/slot latency is real but only when the data is
  not in L2. The VM L2 is 2 MB, the i9 L2 is 256 KB: **the VM understates tape cost**; I will bound it
  with the cold run, not claim it.
- **P5** `Y / M ≤ 0.20`: clamping every LONG copy to 16 B changes the visit by less than 20 %: bytes are
  not what a visit costs. (i9 pricing says copy = 1.7 ns = 12 % of 14.1.)
- **P6** Build A (production inline kernel) vs build B (pre-P6 route), warm, whole page spell: A/B in
  **[0.72, 0.85]** (branch journal on the Xeon: PB6 0.744 of P0). The marginal LONG visit shrinks from `M_B`
  to `M_A` by **≥ 25 %**.
- **P7** Callgrind branch-sim on the production kernel (simulated predictor, flagged as such): **0.8–1.6
  mispredicts per LONG visit**, **≥ 55 %** of all mispredicts of the loop in LONG-entry / length-class /
  copy-loop-trip branches; instructions per LONG visit (excl. copy) 30–50, per short code 11–16.
- **P8** CRC: the production tile CRC adds a *constant per byte* (≈ 0.05–0.12 ns/B at 1 T on the i9
  clmul route) and **does not vary with the LONG count** at fixed `n`; so its contribution to the LONG
  slope of the m3 fit is **≤ 1 ns**. RLE1 enters m3 through its own regressor (31.7 ns/run); its
  contribution to the LONG slope is **≤ 2 ns**.
- **P9 (fresh route)** In the fresh `mmap` run the first-touch cost per output byte is roughly
  independent of the stream, so `T_fresh − T_warm` is ≈ equal for `real`, `short`, `long`, `sorted`,
  `exact` of the same output length. Consequence registered: any kernel change that moves `M` by ~Δ ns
  moves the *fresh* time by less than Δ, because the faults are neither reduced nor overlapped with the
  stall (the spell-long-fresh-transfer NO-TRANSFER result). Miss: fresh gain ≥ 80 % of the warm gain.
- **P10 (model error, post-hoc but registered as a claim)** The m3 LONG coefficient is not identifiable
  beyond ±2 ns from the 233 blocks: `corr(m, long) = 0.863`, `n` constant. Adding per-block `trans`
  (S↔L transitions) lowers it to ~11.5; length-class refits are non-monotone (17–32 B: 11.6, 33–64 B:
  17.5, 65–128 B: 10.9, > 256 B: −13). Claim: at least **25 %** of the 14.1 ns is model error
  (collinearity + pre-P6 kernel), at least **40 %** is mispredict/exposed-latency work that overlaps
  nothing, ≤ 15 % is copy bytes.

## 3. What would have to be true for a candidate to matter (frozen)

A change is credible only if, on the **fresh** `decode_parallel` route, it moves wall time by more than
the measured run-to-run interval of the public API (`api_s` 143.6 ms; interval ≈ ±1 %): the whole-decoder
price is `ΔT_spell_per_visit × 1.708 M × 4 / 10 workers` only on a route where spelling is on the critical
path and its stalls are not already overlapped with first-touch faults. A candidate that only lowers `M`
on warm buffers is priced as pooled-only (in-memory reader / recycled buffers) and not carried to
`decode_parallel`.

## 4. Kill criteria

- If `I/M < 0.3` and `B/M < 0.2`: the residual is not branch/overlap work; look at stores/dependent loads.
- If `S` or the cold run is ≥ 30 % of `M`: the residual is the dependent source load; candidates are then
  data-layout (tape order/prefetch) and the lever is the constructor, not the kernel.
- If fresh gain ≥ 80 % of warm gain for the same kernel delta: spell-long-fresh-transfer's NO TRANSFER
  does not generalise and a kernel candidate must be re-priced on the fresh route.
- If no stream isolates more than 25 % of `M` as removable on the fresh route: stop the visit analysis,
  go to the strip-construction question (fixed ≈ 33 ns per strip) under the constructor-first gate.
