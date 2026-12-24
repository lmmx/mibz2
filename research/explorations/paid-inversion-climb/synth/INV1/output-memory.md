# INV1 cell: output-memory (output memory behaviour at ten workers)

Inventor worker of `explore--paid-inversion-climb`, cell **output-memory**. Build-free: Python 3 + numpy on recorded
per-block costs and the in-situ IMC readback only. Pins: decoder `10ffe9de12b6` (`/home/user/scratch/pic/base/src`),
#3940 head `3e28f5db` (read for its scratch set only), per-block inputs `research/cost-map/results/block-costs.tsv` and
`stage-times-vm.tsv`, in-situ IMC/PMU `synth/C/scripts/out/l3evict_imc.json` (bundle
`origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz`, sha256 `6239a09c...`). Status: **complete**
(one candidate, one sub-bar component kept for composition).

Scripts (`synth/C/scripts/`, outputs in `synth/C/scripts/out/`): `om_pool.py` (the pool's job order), `om_cache.py`
(shared-L3 traffic of that order; it imports climb b's `l3evict_sim.Cache` unchanged), `om_price.py` (calibration and
charged price). Everything timed here is a model (UNKNOWN as a time); no new body has a wall time.

## 0. Prior records read for this cell

| row | what | binding / status |
|---|---|---|
| L131, L184 D, L254 | NT stores on demand-zero output | NT on zeroed lines writes twice; +48-58 ms sys |
| L176, L198 | helper prefault (B2/B3), MPW B4 | CPU 1.0285 against 1.02; system-to-user shift |
| L197, L273, L274 | MADV_HUGEPAGE, owned 2 MiB extents | compaction 1.95x; FRAG |
| L255, L256 | per-block / 128 KiB MADV_POPULATE_WRITE | 1.0373; 0.9911 with a sys-to-user shift |
| L260 + group verdict | first touch | a measured floor, 12.5-17.3 ms wall |
| L264, L266, L280 | UFFDIO_COPY, settle-then-install, scratch zeroing | 0.953/1.007; rule; SHARE+MODEL |
| L278 | chunk-congruent placement; build in the output pages; own page tape | MOVE+COVER; 0.975/0.971/1.000; 1.014 |
| L151 | buffer affinity (writer identity) | DRAM +0.6-0.7 GB; **LIFO beats writer identity** |
| L153 | staggered phase pool | +0.421 GB DRAM |
| **L189** | producer-emitter split, fixed 8P+2E .. 5P+5E | **KILL (paper): HAND-OFF + PRICING-ERROR**; 0.44x .. 0.92x |
| L259 | epoch-edge scratch ownership | perfect block order <= 0.7% x4 |
| L262 | worker-owned teardown | 1.007 |
| **L263** | early length / own-worker finish (VM, 4 workers, 2 MiB L2) | 290 -> 122 cross finishes 0.987 [0.958, 1.019]; oracle 0.969 [0.938, 1.001]; distinct 1.004. "The i9's L3 cost of waiting blocks is not measured." |
| scheduling bound | call time less CPU over workers | 4.2 of 136.5 ms x4 (idle and serial time only) |
| climb b E1 / E2 | CLFLUSHOPT retirement of finished output; DRAM-traffic bound | E1 candidate (ceiling 25.15); E2: 4.121 B/B forbids < 102.0 ms wall |
| **#3936** (research/output-residency, 86c7749e) | replay of v0.5.35's direct route, 10 workers, i9 cache shape | 95% of a block's own buffer lines are written before read; clflushopt retirement removes 57% of the dead-line fetches but costs 1.065 [1.035, 1.097] on the VM (STOP); **buffer overlays O1-O4 remove 38-56% with no per-line cost**, queued for the i9 (`bench-output-residency-i9`); the 6.8% direct-minus-stream cycle excess is not yet attributed |
| `AliasedLinks` (wiring, INV1) | Syms/Runs inside the links allocation | registered by the wiring cell |

Live holds (`map/live.md`): #3940 holds Pass 1, the run records and `ret_start`. Nothing here draws on them. They are
priced on #3940's head all the same (section 2.1), because #3940 removes the run records from the scratch set
(`src/runs/ranks.rs:3-7` at 3e28f5db: "there is no record and no first pass"), and that shrinks the pool this cell
recovers. #3936's overlays and climb b's E1 are not repeated: nothing below adds an instruction per line or moves a
buffer.

## 1. Reference: what the shipped output path does and costs at ten workers

**Job order** (`placed/contiguous.rs:309-363`). `Pool::take` gives a ready Finish at `front` precedence. Failing that,
it gives a Plan if `next - front < window` (40 = 4 x workers), and otherwise waits on the condvar. The Plan takes its
Buffer from the LIFO free list at `take()` (`:333`). The chase writes the page tape `Buffer.pre` at the end of the
Plan. The Finish spells into the exact destination slice and pushes the Buffer back (`:362`). Any worker may finish
any block. Measured, 290 of 932 Finishes on x4 were cross-worker (L263), so about 69% are finished by their own
planner.

**DRAM traffic** (in situ, 0.5.35, x4, 10 workers; `l3evict_imc.json`): 4.121 B per output byte (read 1.80, write
2.31) at 25.45 GB/s, 75.1% of the 33.9 GB/s IMC ceiling. The floor is 1.407 B/B: fresh pages (1.06 KiB read and 4.12
KiB written per 4 KiB page) plus two passes over the input. **Induced traffic is 2.709 B/B (65.7%): 1,282.2 KB read
and 1,155.8 KB written per block.** At this traffic the call cannot be faster than 102.0 ms wall (E2). 10 GB/s needs
at most 3.39 B/B, or 2.88 at 85% of the ceiling.

**Footprint per block** (code.md section 7, block-costs.tsv means): symbols 107 KB, run records 140 KB, ranks of at
least 228 KB and a word tape of 141 KB in the work area, links of 445 KiB over strips and arena, bands 28 KB, and a
dictionary of 31-57 KB. That is about 1.1-1.4 MB of scratch, plus the page tape (248 KB used, 278 KB reserved) and
900 KB of output.

**The pool this cell can recover.** The i9 stage counters (0.5.33) give the direct route minus the streaming route as
mtf 7.37, pass1 15.85, induction 23.96, wiring 33.83 and chase 22.83 ms x4. That is **25.96 ms x1** of Plan-stage CPU
added by the output's cache pressure. #3936 counts the same excess as 495 M cycles (6.8%), with wiring's IPC falling
from 1.55 to 1.02. How much of it is induced traffic is UNKNOWN until an i9 run with L3-miss counters (#3936's
registered recipe). It is carried as 1.0 for the ceiling, 17.5/25.96 = 0.674 without wiring for the central case (as
E1), and 0.5 for the low case.

**Why the shipped order loses the scratch** (derived; x1 CPU us per block on the 10t_direct route, Plan P = 935,
Finish F = 549). Every worker alternates Plan and Finish, so all ten scratch sets are live and each is reused every
P + F = 1,485 us. In that interval the pool writes about 8.9 MB of output that is never read again (932 x 900 KB over
139 ms). It also touches about 11-13 MB of the other workers' scratch and 3.5 MB of page tapes. The total, about 23-25
MB, is more than the 20 MiB L3. The scratch lines are dead when they come back (#3936: 95% are stored to before they
are read), so each costs an RFO fill and a dirty write-back.

## 2. Candidates

### 2.1 OM1 `om-role-affine-pool`: four finisher identities, six planners, a 24-block window, the page-tape Buffer bound at the chase (CANDIDATE)

**Typed signature.** This is a schedule change only: each job keeps its shipped reads and writes. Plan: `RawRuns ->
Syms -> Runs -> ThinQ -> Strips -> Arena -> Induced -> Bands -> Links -> Tour` (the page tape, in a Buffer). Finish:
`Tour + Bands (dictionary, in the Buffer's Program) -> Output`. Two new artefact types are appended to
`synth/types.md`:
- `RoleAffinePool`: the job-take state, which is a fixed role per worker, the window, and the shipped
  front/next/pending/free.
- `LateBuffer`: the binding of a free Buffer to a Plan at its chase start.

root_sig: #4010 has no schedule root. The closest is `Tour -> Output`, the Plan-to-Finish hand-off of the page tape.
Replaces: the shipped `Pool::take` rule (`contiguous.rs:309-343`) and the Buffer binding at `take()` (`:333`). No stage
body changes. The saving accrues in the route excess of mtf, pass1, induction, wiring and chase.

**Mechanism** (exactly as `om_pool.py` policy `affine:4:0:24` plus `late_bind`):
1. Workers 0-3 are finishers. `take()` returns the ready Finish at `front`. Failing that, it returns a Plan if `next -
   front < W` (a fallback Plan, on cold scratch). Otherwise it waits.
2. Workers 4-9 are planners. `take()` returns a Plan if `next - front < W`. Failing that, it returns the ready Finish
   at `front`. Otherwise it waits.
3. W = 24 (shipped: 40).
4. LateBuffer: the Plan takes no Buffer at `take()`. `try_program` pops one (LIFO, under the pool lock) at capture,
   immediately before the chase writes `pre`, and `prog.reset()` moves there from Plan start. The decline paths that
   write `buf.pre` earlier (`invert_and_unrle_runs`, small blocks) bind at their own start.

**Novelty fact.** A Finish touches no scratch: only its Buffer, its output slice and one 32 KiB CRC tile. A worker
that only finishes therefore has a scratch set that is dead for the rest of the call. The L3 drops it once and never
fetches it again. Fixing four workers to finishing does two things:
- It cuts the live scratch sets from ten to six.
- It lets the six planners plan back to back, so a planner's scratch is reused every P = 935 us instead of every
  P + F = 1,485 us.

The live set falls from about 24.6 MB (10 x 1.34 MB scratch, 8.95 MB of output in P + F, 2.2 MB of pending tapes) to
about 17.8 MB (6 x 1.34 MB, 5.64 MB of output in P, 3.85 MB of pending tapes, 0.3 MB of input), under the 21 MB L3.
No data path gains an instruction, and every core stays busy because the fallbacks keep the pool work-conserving.

LateBuffer gives each chase the Buffer freed most recently before the chase, rather than before the Plan. The page
tape's dead interval shrinks by 0.8 P.

Neither change is a recombination of the 34 known operations. No STOP covers the job order's effect on the shared L3:
- L189 fixed the split for instruction specialisation.
- L151 pinned Buffers to writers.
- L153 staggered phases.
- L263 and L259 moved finishes and scratch release.

**Exactness: PROVED (by inspection of the shipped invariants).** The output bytes depend only on each block's input
and its destination offset. The rule changes which worker runs a job, when it runs, and which free Buffer a Plan
gets. The invariants that make the shipped pool exact still hold:
- Finish(i) is taken only once plan i is published and i == front. Its offset is the sum of the published lengths
  before it, so the `dst` slices stay disjoint and ordered.
- A Buffer has one owner from pop to push.
- The window bounds `pending`.

`T.possible` does not apply, because there is no new value artefact. The model checks completion: every policy
finishes all 1,724 jobs (`assert pool.front == pool.N`).

**Counts** (`om_pool.py`; x4 = 4 x 431 blocks, ten workers, x1 CPU us per job; makespans are model values, not wall):

| | shipped | OM1 (affine 4, W 24, late) |
|---|---:|---:|
| own-worker Open finishes (of 932) | 548 (measured 642) | 31 |
| Plans after a Finish on the same worker ("cold") | 739 | 100 |
| pending Buffers mean / p90 / max | 6.41 / 11 / 18 | 10.99 / 16 / 19 |
| Buffers allocated (late binding) | 28 (25) | 29 (26) |
| finish wait after plan, mean | 138 us | 475 us |
| makespan / idle share | 139.24 ms / 0.49% | 139.10 ms / 0.40% |

Shared-L3 traffic comes from `om_cache.py`: a 16-way L3 at 1/8 scale. kappa scales the scratch footprint. It is
calibrated per policy so that the shipped order reproduces the measured 1,282.2 KB read per block, and `om_price.py`
interpolates between runs.

| policy | kappa_cal (scratch S_eff) | shipped R / W KB per block | OM1 R / W | removed (R+W) |
|---|---|---:|---:|---:|
| LRU | 1.191 (1.31 MB) | 1,282 / 1,293 | 666 / 657 | 0.486 |
| QLRU (Skylake-family dedicated sets) | 1.216 (1.34 MB) | 1,282 / 1,291 | 657 / 648 | 0.492 |
| QLRU-A (set dueling) | 1.249 (1.38 MB) | 1,282 / 1,280 | 655 / 643 | 0.493 |
| SRRIP | 1.475 (1.62 MB, outside the 1.1-1.4 MB hot set) | 1,282 / 1,271 | 595 / 557 | 0.549 |

Removed share of each component at the same calibration:

| component | removed |
|---|---:|
| affine 4 with W 40 | 0.393-0.416 |
| affine 4 with W 24 | 0.423-0.436 |
| LateBuffer alone on the shipped order (OM2 below) | 0.060-0.074 |
| all together (OM1) | 0.486-0.493 |

These numbers already include the fallback Plans, the longer tape residency and the extra pending tapes. Tape fills
rise, but scratch fills fall by more.

**Charged cost, itemised** (ms x1; floor / realistic / high):

| item | count | price | ms x1 |
|---|---|---|---|
| hand-off: extra cross-worker finishes | 642 - 31 = 611 x4 = 152.75 x1 | the planner's L2-resident tail of tape and dictionary, read by snoop instead of an L2 hit: 0.3 / 2 / 6 us per block (argued below) | 0.046 / 0.306 / 0.917 |
| extra Buffers | 26 vs 25 (late) | one first touch of 285 KB, at 5,308 cycles per 4 KiB page and 4.9 GHz | 0.019 / 0.019 / 0.019 |
| take() role test | 2 x 932 takes x4 | 0 / 20 / 50 ns: a branch fixed per worker (always predicted), under the lock already held | 0 / 0.009 / 0.023 |
| LateBuffer pop at chase start | 932 Plans x4 | one more lock round trip, 60 / 150 / 400 ns | 0.014 / 0.035 / 0.093 |
| **total** | | | **0.08 / 0.37 / 1.05** |

Hand-off price:
- On the VM (2 MiB L2) the whole tape stays in the planner's L2, so L263's own-finish effect is the upper end.
- On the i9 the chase reads links at random over 445 KiB (about 7,100 lines, each touched about 16 times) while it
  writes the tape once (about 3,900 lines). An LRU 256 KiB L2 at the end of the chase holds the last 4,096 distinct
  lines. In the final 5% of the chase, 55% of the link lines are touched again (3,910 lines), against 195 tape lines.
- So an own-worker finish on the i9 gains at most a few hundred L2 hits of tape, plus the L2-resident part of the
  dictionary: 0.3-6 us per block.
- L189's 15-20 us priced the whole 230-285 KiB transfer. On the i9 an own-worker finish also pays that from L3.
- A pessimistic transfer of L263's point estimate (0.987 for 168 fewer cross finishes, unresolved), scaled by the
  i9's L2-resident share (0.1-0.26 of the tape), gives 1.7-4.3 ms x1 for 611 more cross finishes. That is the named
  risk. It is not in the low row, because the VM result is unresolved and the scaling is a guess.

**Bookkeeping: the state that keeps the result exact, charged on every unit.**
- `role[w]`: one byte per worker, set at spawn and read at every `take()`. It is charged on all 1,864 takes x4, not
  only on those whose choice changes.
- The window W: a constant.
- The shipped `front`, `next`, `pending`, `plans` and `free`: unchanged.
- For LateBuffer, a handle from the Plan to the pool's free list: one lock round trip on every Plan, charged on all
  932.

No subset is identified, and no store, random access or data-dependent branch is added.

**Savings.** Pool 25.96 ms x1.

| case | how it is computed | ms x1 |
|---|---|---:|
| **ceiling** | footprint-consistent policies (LRU, QLRU, QLRU-A), best removed 0.493, attribution 1, cost floor 0.08 | **12.73** |
| ceiling, SRRIP calibration (1.62 MB scratch, outside the hot set) | | 14.17 |
| **realistic** | QLRU-A 0.493 x 17.5 ms (attribution 0.674) - 0.37 | **8.27** |
| low | LRU 0.486 x 12.98 ms (attribution 0.5) - 1.05 | 5.26 |
| low, with the pessimistic L263 transfer | | about 1.9-4.6 |

- Wall time, at the one-stage translation of 0.385: about 4.9 ms for the ceiling and 3.2 ms for the realistic case,
  out of 135.9.
- DRAM traffic per output byte falls from 4.121 to 2.78-2.80 B/B (2.63 with SRRIP). E2's floor at this traffic falls
  from 102.0 to 68.9 ms wall (QLRU-A), under the 83.9 ms of 10 GB/s. DRAM traffic would no longer rule out the
  target.

**#3940's head** (3e28f5db). The run records (140.1 KB per block) leave the scratch set, so kappa is scaled by 0.873.
The model's shipped induced traffic falls to 2,099-2,130 KB per block, and the pool shrinks to 21.3-21.5 ms x1
(model-scaled, UNKNOWN). OM1 removes 0.485-0.496 of it (0.531 with SRRIP). That is 10.4-10.6 ms at attribution 1, so
**after the cost floor the ceiling is 10.3-10.5, at the bar** (10.7 with SRRIP). The central case is 7.0-7.2, about
6.8 after cost.

**Held-out shape** (`OM_REGIME=heldout`). This is an assumed shape, not a capture: m/n 0.2247, m-proportional terms x
1.773, and symbols and runs x 1.3.
- The scratch is 1.84 MB per block before kappa (2.2 MB effective), and the page tape is 622 KB.
- Six planners' scratch alone is about 13 MB. Adding 5.9 MB of output per Plan and about 6 MB of pending tapes, the
  live set stays over the L3 at every finisher count.
- With E 4 and W 24, OM1 removes only 0.093 (QLRU), 0.095 (LRU) and 0.118 (QLRU-A). The model pool is larger (5.46-5.65
  MB induced per block, 55-58 ms x1-equivalent), so this is 5.2-6.8 ms at attribution 1 and 3.5-4.6 central.
- With W 16 (QLRU), E 4 removes 0.133 (7.4 ms at attribution 1) and E 5 removes 0.144 (8.1 ms). Both add 1.4% model
  idle (makespan 198.5 against 195.8 ms).

So the mechanism pays where `(10 - E) x S_eff + output written in P + pending tapes` fits in the L3. Wikidata x4
does (S_eff 1.31-1.38 MB); the held-out shape does not.

**Unpriced (UNKNOWN) effects, in both directions.**
- The attribution of the 25.96 ms pool to induced traffic. This is the largest unknown; #3936 says the same.
- The i9's real L3 policy and its hardware prefetchers. Four policies are modelled, and the closest is the
  Skylake-family QLRU of Abel and Reineke. Prefetchers are not modelled. The 8-worker in-situ run reads more per
  output byte (2.27 against 1.80 B/B), the opposite of what a pure capacity model predicts. A load-dependent prefetch
  component would shrink what any capacity mechanism removes.
- Upside not counted:
  - At the same wall the IMC load falls from 75% to about 51% of its ceiling. That lowers the latency of every
    remaining miss (STALLS_MEM_ANY is 79.0 ms x1 in situ).
  - The in-situ fault price (5,308 cycles per page, against 4,270 in the W = 10 micro, about 10.8 ms x1 of kernel
    time) may include contention that four concentrated faulters would relieve.
- Robustness of W = 24 on corpora with long single Plans, which are what the window exists for
  (`contiguous.rs:307-308`).
- Composition. #3936's overlays and #3940 shrink each scratch set, while OM1 shrinks the number of live sets and their
  reuse interval. They are sub-additive: OM1's pool on #3940 is already 18% smaller.

**Uncertainty 0.6. Plausibility 0.35.**

Prior records it might repeat:
- L189 (fixed producer/emitter split). Three changes remove L189's binding:
  - The pool stays work-conserving through fallback Plans and Finishes: model idle is 0.40%, against L189's 0.44-0.92x
    throughput.
  - The hand-off is priced from the i9's L2-resident tail, not the whole transfer.
  - The saving is a measured traffic pool (2.709 B/B, 25.96 ms) rather than a per-fill price. L189's error was 53
    cycles per fill against about 3.
- L151: OM1 keeps LIFO and does not pin Buffers to writers.
- L263: OM1 goes the other way (all finishes cross-worker) and carries L263's unresolved VM result as its main risk.

**Witness.**
```
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om_pool.py
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om_cache.py --policies QLRU --kappas 0.9,1.0,1.1,1.2,1.3 --arms shipped,affine_4 --tag sweep-QLRU
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om_cache.py --policies QLRU --kappas 1.2,1.25 --arms shipped-late,affine_4_0_24,affine_4_0_24-late,shipped --tag arms-QLRU
   (likewise LRU 1.15,1.2; QLRU-A 1.25,1.3; SRRIP 1.45,1.5 --tag arms-<policy>; #3940: --policies LRU,QLRU,QLRU-A
    --kappas 1.0,1.1 --arms affine_4_0_24-late --tag p3940, and SRRIP 1.25,1.35 --arms shipped,affine_4_0_24-late --tag p3940-SRRIP)
OM_REGIME=heldout python3 -I .../om_pool.py --policies shipped,affine:4,affine:3,affine:4:0:24,affine:3:0:24,affine:4:0:16,affine:5:0:16
OM_REGIME=heldout python3 -I .../om_cache.py --policies QLRU --kappas 1.216 --arms h-shipped,h-affine_4_0_24-late,h-shipped-late --tag h-QLRU
   (likewise QLRU-A 1.248 and LRU 1.19 with h-shipped,h-affine_4_0_24-late; QLRU 1.216 with h-affine_4_0_16-late,h-affine_5_0_16-late --tag h-QLRU-w16)
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om_price.py
```
Inputs: block-costs.tsv and stage-times-vm.tsv (cost-map), `l3evict_sim.Cache` (climb b, unchanged), and the in-situ
induced read of 1,282.2 KB per block. Key outputs are in `out/om_pool.json`, `out/om_pool-h.json`,
`out/om_cache-*.json` and `out/om_price.json`:
- removed 0.486 / 0.492 / 0.493 / 0.549;
- ceiling 12.73, realistic 8.27;
- on #3940, pool 21.3-21.5 and removed 0.485-0.531;
- held-out removed 0.093-0.144.

A cache run takes about 20 s on an unloaded machine and 1-3 minutes on the shared one.

**Next action.** Add one arm to #3936's registered i9 recipe (`bench-output-residency-i9`), which already times ten
workers with L3-miss counters. The arm is a `Pool::take` policy switch: about 40 lines in `placed/contiguous.rs` (a
role per worker, W, and a free-list pop at capture). One run raises or kills OM1:
- Kill it if IMC bytes per output byte fall by less than 0.4 B/B (the model predicts 1.3).
- Kill it if the Finish stage's cycles rise by more than about 2 ms x1 (the hand-off).

If it advances, the same run gives the attribution that E1 and #3936's overlays also need.

### 2.2 OM2 `om-late-buffer`: the page-tape Buffer bound at the chase, on the shipped order (SUB-BAR, kept for composition)

Signature, mechanism, exactness and bookkeeping are OM1's item 4 alone, on the shipped `take()` rule.
- Removed share of the induced traffic: 0.060 (LRU), 0.062 (QLRU), 0.064 (QLRU-A), 0.074 (SRRIP). On the held-out
  shape (QLRU): 0.046.
- Cost: 0.014 / 0.035 / 0.093 ms x1, one lock round trip per Plan.
- **Ceiling 1.66 ms x1** (footprint-consistent; 1.90 with SRRIP), realistic 1.09, low 0.69.

It is below the bar, so it is not refined. It has no hand-off risk, and it composes with anything that keeps the
pooled Buffers: it is part of OM1's 0.49.

Witness: the `shipped-late` arm of the commands above. Next action: ride along as an arm of the same i9 recipe.

## 3. Cell conclusion

The map's conclusion (no single change of visit structure clears the bar) does not cover the job order. The pool's
order decides two things: how many scratch sets are live, and how much output passes through the shared L3 between
two uses of a scratch line.

A role-affine order with a 24-block window and late Buffer binding (OM1) removes about half of the induced DRAM
traffic in a calibrated shared-L3 model on the target's shape:

| | ms x1 |
|---|---:|
| ceiling on master | 12.73 |
| ceiling on #3940's head | 10.3-10.5 |
| realistic, master / #3940 | 8.27 / 6.8 |
| held-out shape, at most | about 8 at attribution 1 |

It needs no per-line work, and per-line work is what stopped clflushopt retirement (#3936: 1.065 on the VM).

OM1's saving depends on one unmeasured attribution: how much of the 25.96 ms direct-minus-stream excess is induced
traffic. So do E1's and #3936's overlays'. One i9 run of #3936's recipe with the OM1 arm settles it for all three.

Everything else in this cell's directions is already covered:
- NT stores, prefault, MPW, huge pages, uffd, placement and teardown are STOPs.
- First touch is a measured floor.
- Retirement is STOPped on the VM and priced as E1.
- Buffer overlays are #3936's and `AliasedLinks`.

Incident: one `git fetch` of `research/output-residency`, to read #3936's record, created a local remote-tracking ref.
I deleted it at once; no branch, push or other ref changed.
