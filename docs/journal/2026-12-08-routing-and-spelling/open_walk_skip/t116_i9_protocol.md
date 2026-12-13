# T116 stage 3: i9 counters and the pre-registered rule for sixteen lanes

Written 10 December, 15:45Z, before any i9 run. The rule is executable as [predict16.py](predict16.py). Its self-test is in [predict16_selftest.txt](predict16_selftest.txt).

## Builds

All three builds come from the pinned toolchain, and each must pass the stage 2 Callgrind gate: exact bytes and CRC, and K = 8 walk Ir within +5% of shipped K = 4.

| Build | Patch |
|---|---|
| shipped K = 4 | none |
| K = 8, forced unroll | [k8_macro.patch](rust_lanes/k8_macro.patch) |
| K = 16, forced unroll | [k16_macro.patch](rust_lanes/k16_macro.patch) |

Record the stage 2 Callgrind ratio `Ir16 / Ir8` (walk scope). The rule needs it before K = 16 is timed.

## Counters

The i9-10900K has a Skylake-client PMU: 4 general counters per logical core with HT on, plus fixed cycles and instructions. Check every encoding against `perf list -v` on the box and record that output with the results.

| Name in `perf` | Encoding (event/umask, cmask) | Meaning | Used for |
|---|---|---|---|
| `cycles`, `instructions` | fixed | — | walk cycles C, instructions I |
| `l1d_pend_miss.pending` | 0x48/0x01 | sum over cycles of outstanding L1D demand misses | P̂ numerator |
| `l1d_pend_miss.pending_cycles` | 0x48/0x01, c1 | cycles with at least one outstanding | P̂ = pending / pending_cycles, the achieved overlap |
| `l1d_pend_miss.fb_full` | 0x48/0x02 | cycles a demand miss waited for a free fill buffer | whether P is capped by the 12 fill buffers |
| `cycle_activity.stalls_l2_miss` | 0xA3/0x05, c5 | execution-stall cycles while an L2-missing demand load is outstanding | exposed stall cycles S |
| `cycle_activity.stalls_l3_miss` | 0xA3/0x06, c6 | same, for L3 misses | checks that edge misses are L3 hits |
| `mem_load_retired.l2_miss`, `mem_load_retired.l3_hit` | 0xD1/0x10, 0xD1/0x04 | retired loads missing L2 / hitting L3 | calibrates the replay's miss counts* |
| `uops_issued.any` | 0x0E/0x01 | issued uops | uops per instruction, for the reorder-buffer cap |

\* The replay's 1,024 sets × 4 ways × 64 B is the i9's L2 geometry (256 KiB, 4-way), so `mem_load_retired.l2_miss` is directly comparable with the replay's shared misses.

**Groups, to avoid multiplexing** (fixed `cycles` and `instructions` in both):
- **A:** `pending`, `pending_cycles`, `stalls_l2_miss`, `uops_issued.any`;
- **B:** `fb_full`, `stalls_l3_miss`, `l2_miss`, `l3_hit`.

**Walk scope.** Run `perf record -e <event>:u -c <period>` for each event, then `perf report --stdio --sort symbol`. Sum samples × period over `Walk>::run::<K>` for every K, `spill_word`, `flush_full_chunk` and `start`. Choose periods so that the walk collects at least 10⁵ samples per event.

Also take whole-run `perf stat -e <group>:u` totals. Callgrind shows the 4 → 8 instruction change lies wholly in the walk (+35.78M whole run against +35.43M walk only), so whole-run differences are a cross-check on the walk scope.

**Protocol.**
- `taskset` to one core; record the core frequency and turbo state.
- Use the Wikidata ×4 corpus and divide every count by 4 passes, so one pass equals the 233 replay blocks.
- R ≥ 10 rounds. In each round, run the three builds × two groups in a fresh random order.
- Store per-round values, not only means.
- **Time K = 4 and K = 8 first.** Run `predict16.py` on their counters and commit its output. Only then time K = 16.

## The rule

**Model.** The model is ChatGPT's 14:58 one-batch overlap, with the overlap cap set by hardware rather than fitted:

    S_K = λ · controls_K + Σ_batches n · max(0, λ · r(h, P̂_K) − hide)
    hide = min(B_K, w_K · d) for steady batches, 0 for starts and first batches
    B_K = ROB / (uops-per-instruction_K · IPC_w,K),  ROB = 224

Where:
- h, d and n come from the replay's batch histogram (`exposure_hist.csv`, 16 anchors);
- P̂_K is the measured overlap;
- w_K = (C_K − S_K) / visits, the non-stall walk cycles per visit;
- r(h, P) is ceil(h/P), interpolated between ⌊P⌋ and ⌈P⌉.

**Why B is not free.** The next batch's edge loads come after the current batch's emission in program order. They can issue during that emission only once they are inside the reorder buffer.

The 1.97 Callgrind walk runs about 32–33 instructions per visit, so a batch's emission is about 130 instructions at K = 4, 265 at K = 8 and 530 at K = 16. Whether 224 entries cover that tail depends on uops per instruction, so it is recomputed from the counters.

At K = 4 the whole emission fits in the reorder buffer. At K = 8 and 16 only its last ROB entries can overlap. That is why the 14:58 ambiguity between B = 64 and B = 128 is a question about the reorder buffer rather than a free parameter.

**Steps and failure conditions.**

| Step | Condition | Outcome |
|---|---|---|
| F0 (build) | Measured I_8/I_4 or I_16/I_8 differs from the pinned Callgrind ratio by more than 0.5% | The builds are not those screened; fix that before reading anything else |
| F1 (calibration) | No single λ reproduces S_4 and S_8 within 2σ (at least 0.1%), with B fixed by the reorder buffer | The round model is wrong for this loop. Sixteen is then timed only as a control, and no model claim is made |
| Prediction (committed before K = 16 runs) | From λ, Ŵ_16 = I_16 / IPC_w,8 and B_16, give the **break-even overlap P\*₁₆** at which predicted walk cycles at 16 equal measured C_8, and the predicted S_16 as a function of P̂_16 | — |
| F2 (test) | With K = 16 measured, its S_16 lies outside the prediction at its own measured P̂_16, ±2σ | The model fails. Sixteen's result stands on its timing alone |
| Verdict | If F2 passes, sixteen beats eight exactly when P̂_16 > P\*₁₆ | Also check `fb_full / pending_cycles` at K = 8: if fill buffers are already full much of the time, P̂_16 cannot rise and sixteen is predicted to lose |

**Self-test** (synthetic counters only, no hardware claim):
- When the synthetic hardware obeys the reorder-buffer cap, the rule recovers λ = 60.0 and gives a break-even P\*₁₆ = 6.28. Conditional on P̂_16 = 5.5 it predicts S_16 = 102.61–102.80M, against a true 102.70M.
- With the cap free, the same K = 4/8 data allow every B from 81.5 to ∞. The unconditional sixteen prediction then spans −15.4M to +23.3M cycles, which is the 14:58 non-identification.
- Data built to be inconsistent are rejected at F1 by the reorder-buffer rule. A free-B fit absorbs them as a spurious B = 16.5.
