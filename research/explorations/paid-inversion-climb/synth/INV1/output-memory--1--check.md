# Check: OM1 `om-role-affine-pool` (cell-output-memory, candidate 1)

Independent adversarial check of [output-memory.md](output-memory.md) OM1: four finisher identities, six planners,
a 24-block window, and a page-tape Buffer bound at the chase (RoleAffinePool + LateBuffer). Build-free. My own
code is in `synth/C/scripts/om1chk_pool.py`, `om1chk_cache.py` and `om1chk_price.py`. The cache probe drives the
inventor's `om_cache` / `l3evict_sim` unchanged, but with my own schedules.

## Verdict

**STOP (kept for composition). Not refuted. Exactness CHECKED, subject to one reset obligation the candidate does
not state. The corrected ceiling is below the bar on every modelled policy.**

| | inventor | checker | class |
|---|---|---|---|
| pool counts (own finishes, cold Plans, pending, Buffers, wait, makespan) | as stated | **reproduced exactly**, in two dispatch models | CHECKED (model) |
| inventor arithmetic 12.73 / 8.27 / 5.26 (SRRIP 14.17) | as stated | **reproduced exactly** from its own outputs | - |
| credit base | 25.96 ms x1 route excess | **19.13** CPI-type part (6.22 is extra retired instructions); 12.10 without wiring | PRICED (counters) |
| removed share of induced traffic | 0.486-0.549 | the same under its calibration; **0.27-0.40** under equally consistent ones; the model gets the sign of the 8-worker cell wrong | UNKNOWN |
| ceiling, master | 12.73 (14.17 SRRIP) | **9.36** (10.42 SRRIP) | PRICED |
| realistic, master | 8.27 | **5.0** (5.05 by L194's in-situ price, 5.60 on the no-wiring CPI base; 2.65 on the alternative calibration) | PRICED / UNKNOWN transfer |
| low, master | 5.26 | **-4.0** | PRICED |
| #3940 head (3e28f5db), ceiling | 10.3-10.5 | **7.6-7.8** (8.3 SRRIP) | PRICED (model-scaled) |
| held-out, at attribution 1 | 5.2-6.75 (W24 arm; best variant 8.07) | **3.8-5.0** (best variant 5.95) | PRICED (model-scaled) |
| exactness | by inspection | protocol model, 18 configurations x 3 implementations, every interleaving: exact **iff every late bind resets `settled_crc` and `Program::len`** | CHECKED |
| novelty | new-representation | **recombination**: a scheduling re-parameterisation of the existing jobs | - |
| plausibility (>= bar on x1 AND held-out) | - | **0.03** (uncertainty 0.6) | - |

To clear the bar, the ceiling must recover 10.58 + 0.08 = 10.66 ms x1. At the best footprint-consistent removal
(0.4935) the base would have to be at least **21.6 ms x1**, more than the whole CPI-type excess (19.13). SRRIP's
0.5489 would need 19.42. So no modelled policy clears the bar on the corrected base, even with every
CPI-type cycle attributed to induced traffic. In the independent in-situ frame, a removed line would have to cost
**at least 11.9 cycles**. L194 measures 2.7 / 6.1 / 13.4 and #3666 about 3.

## 1. Reproduction (task 1)

**Pool model** (`om1chk_pool.py`, my own discrete-event model of contiguous.rs:309-363; jobs scaled as the
inventor scales them). x4 means 1,724 blocks, 932 of them Open, on 10 workers.

| arm | makespan ms | idle | Buffers (late) | own Open finishes | cold Plans | pending mean/p90/max | finish wait us |
|---|--:|--:|---|--:|--:|---|--:|
| shipped (W40) | 139.24 | 0.49% | 28 (25) | 548 | 739 | 6.41/11/18 | 138.1 |
| **OM1** affine 4, W24, late | 139.10 | 0.40% | 29 (26) | 31 | 100 | 10.99/16/19 | 475.0 |
| affine 4, W40 | 139.15 | 0.43% | 41 (36) | 13 | 47 | 14.99/23/31 | 782.7 |
| shipped, 8 workers, W32 | 173.85 | 0.38% | 25 (22) | 615 | 770 | 4.68/8/17 | 100.0 |

- Mean Open P is 935.0 us and F is 548.6 us.
- OM1's Open jobs by worker: finishers take 11-17 Plans and 219-230 Finishes; planners take 146-149 Plans and
  5-7 Finishes.
- The "onepass" and "condvar" dispatch modes give identical schedules. Only the count of waits differs:
  shipped 18 (condvar) against 69 (onepass), OM1 28 against 85.
- **Chase at the corrected 29.2 ms** (prices.md corrections): P = 877.3 us.
  - shipped: 133.78 ms, own 546, cold 747.
  - OM1: 133.83 ms, own 25, cold 62, pending 11.36, wait 483 us.
  - The conclusions do not change.

**Cache model** (`om1chk_cache.py`, probe A). QLRU-A at kappa 1.25 with my schedules:

- shipped 1,283.2 / 1,281.4 KB a block (read / write);
- OM1 655.7 / 643.3.

The inventor has 1283.2/1281.4 and 655.6/643.3.

**Price** (`om1chk_price.py` section 1). From `out/om_price.json`:

- 25.96 x 0.4935 - 0.079 = **12.73**;
- 25.96 x 0.674 x 0.4935 - 0.369 = **8.27**;
- 25.96 x 0.5 x 0.4861 - 1.052 = **5.26**;
- 25.96 x 0.5489 - 0.079 = 14.17.

The four cost items reproduce as 0.079 / 0.369 / 1.052:

- hand-off: 152.75 x1 blocks x 0.3 / 2 / 6 us;
- one extra Buffer's first touch: 0.019;
- role test: 0 / 0.009 / 0.023;
- late pop: 0.014 / 0.035 / 0.093.

The arithmetic is right. Its base is not (section 2).

## 2. The credit base: 19.13, not 25.96 (task 4)

From `research/cost-map/results/i9-prices.json` (stage_counters_i9, default, v0.5.33, x4 medians), 10t_direct minus
10t_stream. The extra retired instructions are priced at the stream route's CPI. The remainder is CPI-type
(`om1chk_price.py` section 2).

| stage | route excess | extra insns (vs stream / vs 1t) | insn part | CPI part | IPC stream -> direct |
|---|--:|--:|--:|--:|---|
| mtf_rle2 | 1.843 | +0.84% / +0.86% | 0.258 | 1.469 | 2.806 -> 2.679 |
| pass1 | 3.962 | +1.51% / +1.82% | 0.464 | 3.288 | 2.809 -> 2.541 |
| induction | 5.990 | **+7.18% / +7.19%** | **3.395** | 2.542 | 2.589 -> 2.465 |
| wiring | 8.458 | **+11.46% / +11.51%** | 1.383 | 7.032 | 1.550 -> 1.018 |
| chase_or_walk | 5.708 | +1.94% / +1.99% | 0.722 | 4.797 | 1.267 -> 1.124 |
| **total** | **25.96** | | **6.22** | **19.13** | (12.10 without wiring) |

- **A residency or schedule change cannot remove retired instructions.** Only the direct route executes the
  extra 6.22 ms. The 1t and stream routes agree with each other to within 0.3%. These instructions are therefore
  the direct route's own code, not memory behaviour.
- The same correction is already recorded twice:
  - b-seed-sys-output-l3-evict--1--check.md:134-155 gives 6.22 + 19.13 for E1, which drew on this same base;
  - w-feed-w-composition--2--check.md:99-111 gives 6.21 + 19.07.
  - The verified accounting adopted it (w-route-stop--verify-accounting.md:205: "Base is the CPI-type excess
    19.07 (check 19.13), not the whole route excess 25.96").
  - OM1 reuses the uncorrected base.
- **The CPI part is itself confounded.** These are named confounds, UNKNOWN in size, and are not credited against
  OM1 beyond the no-wiring realistic:
  - The direct route collects run metadata the stream route does not. On the VM, with output memory matched and an
    L3 of 260 MiB (so no capacity traffic is possible), that metadata costs 3.4 ms of induction and 7 ms of wiring
    (research/composition-probes/chunk-congruent-placement/README.md, "Where a fresh call goes"). This is why the
    realistic drops wiring.
  - 10t_direct runs 10 decoders. 10t_stream runs 8 decoders plus a scanner and a feeder.
  - The i9's L3 hit latency is 2.23x at 10 busy cores against 1.42x at 8 (research/distillate/README.md, L3
    curve), and OM1 keeps 10 cores busy.

## 3. The removed share is not identified, and fails its one out-of-sample test (task 4)

The inventor calibrates one free factor: kappa, which scales the footprint. The aim is for the shipped schedule to
reproduce the measured 1,282.2 KB read a block at 10 workers. That one point does not identify the mechanism.
Two other calibrations fit it equally well (`om1chk_cache.py` probes C, B; `om1chk_price.py` section 4):

| calibration that reproduces shipped = 1,282.2 KB read | LRU | QLRU | QLRU-A |
|---|--:|--:|--:|
| inventor: kappa scales footprint | 0.4861 | 0.4925 | 0.4935 |
| a schedule-independent residual (kappa 1.0 + constant 280-356 KB read, 141-229 write) | 0.3977 | 0.3919 | 0.3696 |
| smaller effective capacity (kappa 1.0; 16.89 / 16.74 MiB) | **0.2938** | **0.2749** | - |

- **Capacity sweep at kappa 1.0** (read / write KB a block):

  | L3 | LRU shipped | LRU OM1 | QLRU shipped | QLRU OM1 |
  |---|---|---|---|---|
  | 20 MiB | 1001.7/1014.5 | 524.0/522.5 | 967.3/977.5 | 495.0/494.4 |
  | 17.5 MiB | 1201.6/1206.7 | 723.8/698.2 | 1174.6/1177.3 | 687.4/664.8 |
  | 16 MiB | 1399.2/1327.1 | 1260.5/1069.7 | 1387.1/1310.1 | 1244.5/1055.7 |
  | 14 MiB | 1366.3/1348.3 | 1162.3/1069.4 | 1355.6/1335.6 | 1130.3/1043.1 |

  - The model is not monotone between 14 and 16 MiB, so its removal carries no three-digit precision.
  - OM1's live set (about 17.8 MB) sits on the capacity cliff. Its removal swings from 0.27 to 0.49 with where the
    cliff is.
- **Out of sample, the model gets the sign wrong.** The bundle `contended-first-touch/run-20261223T164557Z`
  (sha256 6239a09c...fed8, read with `git show`) has an in-situ 8-thread cell.
  - At each policy's calibrated kappa, the model predicts that the shipped schedule on 8 workers (W32) reads
    **807.5-813.5 KB a block, -36.6% to -37.0%**.
  - The cell measures **1,698.1 KB, +32.4%** (write 1,175.2 against 1,156.1).
  - The confound is named: that cell pins 8 workers and the main thread to 8 cores. It shows 2,736 switches
    against 104, a worker busy share of 0.824 against 0.965, and a call of 189.7 ms against 135.9.
  - So this is not a refutation of the capacity mechanism, but it removes the only in-situ support it could have
    had. In the same cell user cycles are 133 M x4 (6.8 ms x1) **lower** while read traffic is 0.46 B/B higher. On
    the i9, cycles do not track DRAM traffic in the direction OM1's credit assumes.

## 4. Price per removed line (task 4)

Each price below implies a cost per removed line. One B/B is 3,276,565 lines x1; 4.9 GHz.

| source | cycles a removed line | OM1 saving at that price (model removal 1.337 B/B) |
|---|--:|--:|
| distillate #3666 (spill priced as fills: "about 3 cycles a spilled line"; research/distillate/README.md:322-323) | ~3 | 1.04 (read lines only) |
| L194 in-situ price (worker-resident-decode/i9/READBACK.md:71-77; 1.83 / 4.05 / 8.96 ms x1 per B/B) | 2.7 / 6.1 / 13.4 | 2.1 / 5.05 / 11.9 (less the 0.37 realistic cost; the top less the 0.08 floor) |
| inventor's implied price | 9.7 realistic, 14.3 ceiling | 8.27 / 12.73 |
| needed for the bar | **>= 11.9** | 10.58 |

- The inventor's implied price is three to five times #3666's measurement. It is at or above the top of L194's
  in-situ range.
- This is L189's binding PRICING-ERROR in a new form. L189's saving "had been priced as DRAM fills at ~53 cycles a
  line when #3666 shows ~3" (stops-b.md:935-941).

## 5. The checker's charged savings (ms x1 CPU; `om1chk_price.py` section 4)

| case | value | derivation |
|---|--:|---|
| **ceiling** | **9.36** | 19.13 x 0.4935 - 0.079 |
| ceiling, SRRIP removal | 10.42 | 19.13 x 0.5489 - 0.079 (SRRIP needs kappa 1.475, not footprint-consistent) |
| **realistic** | **5.0** | 1.337 B/B x 4.05 (L194 gm) - 0.369 = 5.05; cross-check 12.10 x 0.4935 - 0.369 = 5.60 |
| realistic, alternative calibration | 2.65 | 0.745 B/B (removal 0.275) x 4.05 - 0.369 |
| low | -3.99 | 0.745 x 1.83 - 1.052 - 4.3 (L263's pessimistic hand-off transfer, which the inventor kept out of its low row) |
| L194 top price x model removal | 11.9 | 1.337 x 8.96 - 0.079. It exceeds the structural bound 19.13 x 0.4935 = 9.44, so it is not a ceiling. |
| #3940 head, ceiling | 7.59 / 7.74 / 7.68 / 7.84 | the inventor's model-scaled pool (21.26-21.47) x 0.737 (CPI share) x its removal; 7.6-7.8 (8.3 SRRIP) with pass1's whole CPI part removed (pass1 is gone under #3940, w-feed-w-composition.md:275) |
| #3940 head, realistic | 4.5-4.6 | no-wiring CPI base |
| held-out, attribution 1 | 3.83-4.97 (W24); 5.95 best variant (affine 5, W16) | the inventor's held-out rows x 0.737. Its own figures are 5.2-6.75 and 8.07, also below the bar. |
| wall equivalents (x 0.385) | ceiling 3.6, realistic 1.9 ms | separation: charged CPU, not measured wall |

- **Shown, not credited (UNKNOWN causal transfer, the composition record's convention, w-feed-w-composition.md C.3).**
  Lower DRAM rate makes first touch cheaper.
  - The model's cut is 8.25 GB/s of 25.41.
  - At the recorded slope of 65 cycles a fault per GB/s, over 54,613 faults x1, that is **0-6.0 ms x1**.
  - At the bundle's own 10-against-8 slope (102.8; 5,308 against 4,787 kernel cycles a fault), it is 9.45. That
    slope is confounded as above.
  - Fault concentration in four finishers is the inventor's own unpriced upside. It is also UNKNOWN, and could have
    either sign.

## 6. Exactness (task 2)

OM1 changes no stage body. Each Plan and Finish runs the shipped function of the block input, the Buffer's state
and the destination slice. A content-level search would therefore test nothing new: periodic and multi-cycle
blocks, the primary row, the LIMIT cut, block edges and RLE1 all run the same code on the same inputs. The surface
that can break is the pool protocol and the **Buffer state carried between owners**. I modelled both and checked
them exhaustively (`om1chk_pool.py` section 3).

- **Model.**
  - Abstract pool: N blocks, a window, E finishers (E 0 = the shipped rule), `need`, epochs and regrowth as in
    attempt_with.
  - Buffer fields: `settled`, `Program::len` and `runs`.
  - Block kinds: `prog` (capture succeeds), `decl_early` (construction refuses before capture, so
    invert_and_unrle_runs gives Inverted), `decl_cap` (capture refuses after the bind) and `crc` (FinishedCrc,
    settled).
  - Search: DFS over every interleaving.
  - Configurations: N 5-6, 3-4 workers, windows 2-3, E 0-2, and a capacity of 3 that forces `need` and up to 3
    epochs. Two kind mixes; 18 configurations in all.
- **Results.**

  | implementation | states | deadlocks | exactly-once / order / Buffer violations | wrong Finish paths |
  |---|--:|--:|--:|--:|
  | shipped (resets at plan start, contiguous.rs:139-143) | 38,860 | 0 | 0 | 0 |
  | LateBuffer, both resets at **every** bind | 95,830 | 0 | 0 | 0 |
  | LateBuffer, `prog.reset()` at the capture bind only (the candidate's text) | 95,830 | 0 | 0 | **4,275** (11 of 18 configurations; up to 724) |

- **Counterexample (to the candidate as written).**
  1. Block A takes the Program path on Buffer X (`Program::len != 0`). Its Finish pushes X back.
  2. Block B's construction refuses before capture, so B binds at the start of its decline path. It pops X (LIFO)
     with no reset.
  3. `Buffer::finish` tests `settled` first (:220), then `prog.len != 0` (:229). It takes A's Program path for B.
  4. The same happens with a stale `settled_crc` after a FinishedCrc runt.
  - Output stays exact only because the CRC compare in `worker()` (:359) returns None. `pool.cancel()` (:498) then
    fails the attempt (:515), and the call falls back to the public `decode_parallel` (:609): a whole re-decode.
  - The silent residue is a CRC collision, 2^-32 for distinct content. A collision on identical content, common on
    x4, leaves the output correct.
  - On Wikidata the 198 runts a copy take decline paths after Program blocks on LIFO Buffers. The literal
    specification would fall back on essentially every call.
- **Obligation.** Every late bind site resets `settled_crc = None` and `Program::len = 0` before writing the
  Buffer. That is two stores, under 0.001 ms x1. With it, the model shows the stated invariants on every state:
  - `Finish(i)` only at `i == front` once plan `i` is published;
  - destination slices disjoint and in order;
  - one Buffer owner from pop to push;
  - pending bounded by the window;
  - all jobs completed.
- **Class: CHECKED.** This is an exhaustive check of an abstract model against the source. It is not PROVED: there
  is no Lean statement.

## 7. Charges the candidate missed (task 4)

- **The base** (section 2): 2.66 ms x1 at the realistic ((17.50 - 12.10) x 0.4935), 3.37 at the ceiling.
- **Window robustness: UNKNOWN on held-out, not credited, a downside risk.** I multiplied random Plans by a factor,
  same seed, `om1chk_pool.py` section 4. Makespan in ms:

  | heavy-tail case | shipped W40 | affine 4 W40 | **OM1 W24** | idle (shipped / OM1) |
  |---|--:|--:|--:|---|
  | 1 in 10 Plans x2 | 148.17 | 147.86 | **151.01 (+1.9%)** | 0.5% / 2.4% |
  | 1 in 20 Plans x3 | 155.48 | 152.39 | **168.37 (+8.3%)** | 4.2% / 11.5% |
  | 1 in 20 Plans x6 | 243.50 | 236.03 | 262.87 (+8.0%) | 31.2% / 36.2% |
  | 1 in 50 Plans x10 | 209.92 | 204.06 | 217.16 (+3.4%) | 29.7% / 32.1% |
  | 1 in 200 Plans x30 | 401.08 | 400.60 | 412.75 (+2.9%) | 56.0% / 57.3% |

  - W24, not the roles, is what loses. Affine W40 is at or below shipped in every case.
  - Even the mildest case costs 2.84 ms of model wall on x4. At the stage-change factor that is about 7.4 ms x1,
    which would erase the realistic saving on a corpus with that variance.
  - The robust arm does not rescue the bar. Affine 4 at W40 has footprint-consistent removal 0.393-0.416
    (om_price.json), so its ceiling on the CPI base is about 7.9. The inventor's own ceiling for it on the full base
    is 10.5.
- **Hand-off.** L194 (READBACK.md:77: consumption in the decoding worker's cache gives 0.9957-1.0091, own-drain share
  0.18-0.30) supports the inventor's small price. L263's pessimistic transfer of 1.7-4.3 ms x1 belongs in the low
  row and is now there.
- **Late-bind plumbing.** `try_program` needs the pool's lock and free list (one round trip a Plan). This is
  charged by the inventor at 0.035 and accepted. When the free list is empty at capture, the planner allocates a
  Buffer: 26 against 25, charged 0.019.
- **Composition.** OM1 and E1 (EvictOutput) claim the same credit: the five stages' CPI-type route excess from
  induced traffic. They are not additive, and #3936's queued i9 run tests the same lines. In the stack, OM1 belongs
  in the scheduling family. That family is kept at 0 / 2.5 (w-route-stop--verify-accounting.md:209), and OM1
  raises its ceiling only by the residency term above.

## 8. STOP matches (task 3)

- **L189 producer-emitter split** (KILL, HAND-OFF + PRICING-ERROR; stops-b.md:935-941).
  - OM1 removes L189's balance loss with a work-conserving fallback; the model makespan is unchanged at 139.10 ms.
  - Its hand-off is small by L194.
  - It **repeats the pricing error**: the whole saving is DRAM fills, credited at 9.7-14.3 cycles a line against
    about 3 measured (section 4).
- **The recorded base correction** (E1 check; w-route-stop verify, :205) is repeated, not removed.
- **L151 buffer affinity and L153 staggered phase pool** (stops-b.md:905-916).
  - Both predicted that a schedule change would improve residency. On the i9 each measured more DRAM traffic:
    +0.607 / +0.734 GB and +0.421 GB.
  - OM1 keeps LIFO, L151's lesson, but makes the same kind of prediction, with no in-situ support (section 3).
- **L154 NO-HEADROOM** (stops-b.md:918-923). A 2.23x L3 latency appears as only 1.13x in the walk. OM1 is in that
  record's named rescue direction ("L3-traffic reduction per byte"). The removal it would need is not shown.
- **L259 / L262**: the whole-block reordering bound of 0.7% idle. **L263**: own-worker finish, NOISE on the VM.
  These are not binding, because OM1 claims residency, not idle time. L263 does not test the i9's 20 MiB L3.

## 9. Novelty (task 5)

**Recombination: true.** OM1 reorders which worker runs which existing job, re-parameterises the window, and moves
one existing Buffer pop. RoleAffinePool and LateBuffer are scheduler state. They are not a new typed operation, a
new artefact type, or a new representation of an artefact. The fact the inventor names is real and correctly
stated: a Finish touches no scratch. It is a schedule fact about job footprints, the premise of the L189 / L151 /
L153 / L263 family. duplicate_of: none (c1-c17 contain no scheduling body).

## 10. Plausibility, refinement and next action (task 6)

- **Plausibility 0.03** that a body of this shape saves at least 10.58 ms x1 on x1 and on held-out. Uncertainty 0.6.
  - Held-out fails on the inventor's own model at attribution 1: 5.2-6.75, and 3.8-5.0 corrected.
  - On x1 the bar needs both of these at once:
    - a removal above every footprint-consistent calibration, or the extra instructions counted as residency;
    - a price per line near the top of L194's range.
- **Refine hint (the single most valuable step).** Validate the capacity mechanism out of sample before pricing any
  schedule.
  - On the i9, rerun the contended-first-touch probe's in-situ cell at 8 threads **without core pinning**, with IMC
    counters and per-stage cycles.
  - The model predicts induced read 1,282 -> about 810 KB a block (-37%).
  - If it stays above about 1,100, the mechanism that OM1, E1 and every live-set body depend on is dead.
  - If it falls, the same cell prices cycles per removed line directly.
- **Next action (cheapest).** No new spend: read #3936's queued i9 result. It measures whether dead scratch lines
  cost a resolved share of a call (the chunk-congruent-placement reopen condition). OM1 dies if that share is under
  about 3% of the call.
  - Any native arm must use affine 4 with W40 and LateBuffer, resetting at every bind. It must be priced on the
    CPI-type base, and its kill rule is the five stages falling by less than 207 M cycles x4 (10.58 ms x1).

## Witness

Pins:

- shipped source /home/user/scratch/pic/base/src at 10ffe9de12;
- inventor scripts and outputs at 8d44ce5ecb (om_pool.py, om_cache.py, om_price.py, out/om_*.json);
- research/cost-map/results/i9-prices.json;
- bundle `origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz`, sha256
  6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8 (checked in the script).

Commands, run from the repository root:

```
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om1chk_pool.py      # ~10 s -> out/om1chk_pool.json
OM1CHK_PROCS=3 python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om1chk_cache.py   # ~25 min -> out/om1chk_cache.json
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om1chk_price.py     # <5 s -> out/om1chk_price.json
```

Key outputs (verbatim from the JSON):

- `om1chk_pool.json`
  - replay "condvar: affine_4_W24 (OM1 order) +late": makespan 139.1, own_finish_open 31, cold_plans_open 100,
    pending_mean 10.99, buffers 26, finish_wait_us_mean 475.0;
  - "shipped": 139.24 / 548 / 739 / 6.41 / 28 / 138.1;
  - protocol "late_capture_only": wrong_paths 267, 295, 705, 489, 305, 285, 337, 54, 90, 724, 724 (11 of 18), and 0
    for shipped and late_all;
  - heavy_tail "1 in 10 Plans x2": OM1 151.01 against shipped 148.17.
- `om1chk_cache.json`
  - identifiability LRU calibrated_l3_MiB 16.89, removed 0.2938; QLRU 16.74, 0.2749;
  - out_of_sample_8w: model_change_read -0.366 / -0.37 / -0.37 against measured_change_read 0.324;
  - probe A: QLRU-A k1.25 shipped 1283.2/1281.4, om1 655.7/643.3.
- `om1chk_price.json`
  - credit_base total route_excess 25.96, insn_part 6.22, cpi_part 19.13, without wiring 12.1;
  - savings_master ceiling 9.36, ceiling_srrip 10.42, realistic_L194 5.05, realistic_cpi_base_no_wiring 5.6,
    realistic_L194_alt_calibration 2.65, low -3.99;
  - p3940 ceilings 7.59-7.84;
  - heldout_best_attr1_cpi_ms_x1 5.95;
  - per_line: L194 2.7/6.1/13.4, inventor 9.7/14.3;
  - bundle insitu-10 induced 1281.9/1156.1 KB, insitu-8 1698.1/1175.2.
