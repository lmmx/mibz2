# 22 Dec 2026 — Why a long-word visit costs 14.1 ns when its copy costs 1.7

Follow-up to [ground-up-decoder](2026-12-22-ground-up-decoder.md) (#3877). Research only: no `src/`
change, no i9 queue work, nothing near the release. Predictions were committed before any timing
(`31f85f27`, `research/explorations/long-visit-residual/PREDICTIONS.md`); code and raw totals are in
that directory.

## One worked example

Block 3 of Wikidata (118,570 codes, 8,350 LONG visits, 899,970 output bytes), the real `Program`
captured on the public route and spelled by the production kernel (`spell_program_page`, the
default `spell-inline-long` build that `decode_parallel` runs). Callgrind on `lv_emit` alone:

| stream (same slots, widths, tape) | instructions | simulated mispredicts |
|---|---:|---:|
| production order | 1,773,939 | 14,171 |
| shorts only (LONG codes deleted) | 1,272,734 | 460 |
| LONG only (shorts deleted) | 501,610 | 6,088 |
| LONG moved to the end of each page | 1,774,367 | 6,988 |
| LONG moved to the end, every word 64 B | 1,753,732 | 973 |

A short code is 11.55 instructions. A LONG visit adds (1,773,939 − 1,272,734)/8,350 = **60 instructions
and 1.64 mispredicts**; with all branches predictable and every word cut to 64 B it still costs 57.6
instructions and 0.04 mispredicts. Timed on the same data the visit is 39 cycles; the 58-instruction
part is 14 cycles (IPC 4) and the rest is control flow. The copy itself is about 2 cycles.

## The most surprising result

**Two sources of mispredicts overlap, so neither can be priced alone, and the bytes are almost free.**
On the 233 Open blocks (interleaved, pinned, five runs, shares of the marginal visit M):

- Making the LONG *entry* predictable (LONGs at evenly spaced positions, real lengths): saves **0.20 M**.
- Making the *lengths* predictable (every LONG 64 B, real positions): saves **0.19 M**.
- Both (no data-dependent branch at all): saves **0.65 M**. 0.20 + 0.19 is 0.39; the other 0.26 M exists
  only when both are removed, because the second stall hides under the first.
- Copy bytes: clamping every LONG to 16 B saves 0.14 M (2.3 ns); fixed 64 B saves 0.19 M; the 48 B
  between them cost 0.27 ns, so **a hundred bytes of copy is about 0.6 ns, 4% of the visit**; the rest of
  what looks like "copy" is the length-class branch.

So the 14.1 ns is not slow copying and not one mispredict: it is about 1.5 mispredicts' worth of
control flow (0.65 of the visit) on top of a 58-instruction floor (0.35).

## What the 14.1 ns unit is

`atlas_primitives.word_copy_long_exit` is the LONG coefficient of a 3-term least-squares fit
(`rows + LONG words + RLE1 runs`) to 233 per-block i9 times of the *settled walk* (m3, pin `9a5bb2f5`,
18 Dec — before P6/PB6 were adopted). It prices the old default kernel: leave the chunk loop on
`ChunkHit::Long`, `long_word`, bound checks, `copy_long_slice` into libc `memmove`, re-enter. Three
facts about it:

1. **No default route runs that kernel now.** `worker-kernel-stack` (0.5.35) contains `spell-inline-long`,
   a global cfg; `Program::emit` (decode_parallel) calls `spell_program_page → spell_codes_fast`, the
   in-loop PB6 copy. I rebuilt both the default and the 0.5.34 configuration
   (`--no-default-features --features out-scratch-flat,par-fused`, which runs the movemask
   `Program::spell`) from `origin/master` and fed both the same captured programs.
2. **It is poorly identified.** corr(rows, LONG) = 0.863 across the blocks and `n` is constant
   (899,809–900,000), so per-byte, per-transition and cache effects load onto it. Refits
   (`results/refit_m3.txt`): add LONG→SHORT transitions and the coefficient falls to 11.5 ns
   (transitions 3.1); split by length class and it is non-monotone (17–32 B: 11.6, 33–64: 17.5,
   65–128: 10.9, > 256: −13.3 ns). Leave-one-out error is 9–10 µs per block; the coefficient
   cannot be pinned tighter than about ±3 ns.
3. **It is a different ratio.** The i9 unit is 27 short codes (14.11 / 0.52 ns). On the production
   kernel here a visit is **15.7 short codes** (233 blocks) and 16.9–17.1 on two distinct 120-block
   Wikidata samples (chunks c00 and c07); the 0.5.34 kernel is 16.2.

## Measurements (VM Xeon, measured 2.73 GHz, 233 Open blocks, 209.69 MB, pinned core, min of 15 reps)

The VM drifts 10–30% between runs, so every share below is computed inside one run and then the
median over runs is taken; absolute milliseconds are not comparable across runs.

| quantity (per LONG visit, share of M) | 233 blocks | c00 | c07 |
|---|---:|---:|---:|
| M (ns) / short code (ns) | 14.4 / 0.92 = 15.7× | 16.9× | 17.1× |
| isolated visit (LONG-only stream) | 0.53 | 0.39 | 0.38 |
| LONG to end of page (entry branch predictable) | 0.42 | 0.58 | 0.57 |
| LONG evenly spaced | 0.20 | 0.47 | 0.48 |
| source tape redirected to a hot prefix | 0.05 | 0.03 | 0.01 |
| clamp to 16 B / fix to 64 B | 0.14 / 0.19 | 0.09 / 0.12 | 0.09 / 0.12 |
| no data-dependent branch left | 0.35 left | 0.31 | 0.31 |
| cold caches (64 MB sweep before each rep), added | +5.6 ns (+39%) | — | — |
| 16 B stores advancing 1.56 B vs 16 B (excess stores) | 1.04× slower for exact | 1.05× | 1.06× |
| tile CRC inside `emit` | 0.043 ns/B, 8.9–9.1 ms | — | — |

Reading it: the **floor (0.30–0.35 M) is stable across corpora; the split of the control-flow part
between entry and length-class is not** (entry is 0.20 on the 233 blocks and 0.47 on the distinct
chunks). A kernel tuned to one split would not carry. Tape access is 1–5% of a warm visit.
Excess 16 B stores cost nothing measurable (exact aligned stores are 4–6% slower, not faster).
CRC is 0.043 ns/B and is constant at fixed `n`, which is why it cannot appear in the LONG slope of
the fit; charged per LONG visit it would be 5.3 ns, so a ledger that divides stage cost by visits
double-counts. RLE1 is not in this kernel at all on `decode_parallel`: `interval_rle::edited_length`
edits the dictionary before the tour, so the spelled bytes are final (Track T has it as its own
regressor, 31.7 ns per run).

### Fresh versus pooled output (single thread, paired warm/fresh per stream)

Fresh = a new `mmap` per rep with first touch inside the timed region.

- First touch costs 46 ms for the whole 209.7 MB (0.22 ns/B, 0.9 µs per 4 KiB page); every stream with
  the same output length pays 45–46.5 ms. **It scales with bytes, not visits**, so LONG words carry 81%
  of it: 35.7 ms against 16 ms of control-flow cost in the same stream. On the fresh route a LONG
  visit's first touch (~21 ns for its 100 bytes) is larger than the whole control cost (9 ns).
- A control-flow change transfers in a single thread: LONG-to-end-of-page saves 10.2 ms warm and
  10.1 ms fresh (0.98). My prediction P9 said it would not; it was wrong at kernel level. With four
  threads writing disjoint slices of one fresh mapping, fresh − warm is 19.6 ms of 36.6 (54% of the
  stage), 1.5 µs per page against 0.9 single-threaded. The earlier NO TRANSFER of P6 on
  `decode_parallel` is therefore a pipeline effect (what is on the critical path), not a property of
  the kernel, and its interval [0.981, 1.006] could not have distinguished the ≈1.4% that full transfer
  predicts.

### Candidate: one-pass uniform 64 B dispatch (`spell_u64`, research only)

Every code copies 64 B from `buf[off]` (a slot or the tape) and advances by `len`; only `len > 64`
(2.5% of codes) takes an extension loop. Byte-exact on 233/233 blocks.

| route | production | uniform 64 | verdict |
|---|---:|---:|---|
| warm, 1 thread | 38.4–41.3 ms | 38.6–40.9 ms | equal (±1%) |
| fresh, 1 thread, order-balanced | 78.8–84.4 ms | 71.8–77.1 ms | −8.6% to −9.1% |
| fresh, 4 threads, one contiguous mapping | 33.5–38.2 ms | 32.2–39.7 ms | +1.3, +1.3, −1.3 ms: none |
| warm, 4 threads | 17.0–17.5 ms | 16.6–18.4 ms | +6.6%, +8.1%, −5.2% |

An unbalanced first run showed −14% fresh; swapping the order showed that 3.5 ms of it was the order
(pages recycled from the previous `munmap` are cache-warm). The balanced −9% single-thread fresh
effect is real in that setting and **I could not explain it**; it does not survive four threads on one
mapping, which is the shape of `decode_parallel`. Verdict: not a candidate. Single-thread fresh results
must not be carried to the public route either.

## What is removable, what overlaps, what is model error

| part of the 14.1 ns | share | class | evidence |
|---|---:|---|---|
| 58-instruction visit floor (loads, bounds checks, ≤64 B copy) | 0.30–0.35 | **real work, irreducible here** | sorted64/per64 left over; 60 Ir/visit |
| entry + length-class + trip-count mispredicts | 0.65–0.70 | **real, but overlapping** (0.20 + 0.19 ≠ 0.65) | ablations; callgrind 1.64 sim mispredicts |
| copy bytes | 0.04 (0.6 ns) | real, negligible | 48 B between clamp16 and fix64 |
| tape/source access | 0.01–0.05 warm; +0.39 cold bound | overlapped warm; **unknown on i9** (L2 256 KB vs 2 MB here) | `hot`, cold sweep |
| exact versus excess stores | ~0 | not a cost | 16 B-advance vs 1.56 B-advance |
| CRC, RLE1 | 0 of the slope | fixed per byte / separate regressor | 0.043 ns/B; `edited_length` |
| i9 27× versus VM 15.7× | ~40% of the i9 unit | **model error or microarchitecture, not reproduced** | old-kernel exit/re-entry, L2 size, penalty, fit identifiability |

The 39-cycle visit here against the i9's 62–68 cycles closes arithmetically as 41 (this VM's visit
with Skylake-sized penalties) + 10–15 (exit, re-entry, libc dispatch of the old kernel) + ~10
(L3 instead of L2, from the +5.6 ns cold bound). The last two terms are **inferred, not measured on
the i9.**

## Whole-decoder price

Visits: 1.708 M per ×1, 6.83 M on ×4. The control-flow part, if a mechanism removed it for free:
10.3–14.1 ns (the i9 visit between the production scaling 0.73 × 14.1 and the old unit) × 0.65–0.70 ×
6.83 M = 46–68 ms CPU = **4.6–6.8 ms wall on 10 threads: 4.8–7.2% of the 94.49 ms warm, 3.2–4.7% of the
143.6 ms fresh.** PB6 captured −22.9% of the mispredicts, about a quarter of this ceiling, which is the
1.4% that the fresh test could not resolve. The only branch-free alternative measured (uniform 64 B) is
equal warm and does nothing on the multi-thread fresh route. First touch on the fresh route is a larger
LONG-visit cost than any of the above and is untouched by every kernel change.

**No double-digit gain is available from LONG visits: ceiling 7.2% warm, 4.7% fresh at zero cost; no
candidate measured above noise on the route that matters.** The remaining 14 ns is not a kernel
inefficiency; it is the price of branching on irregular positions and lengths.

## The fixed 33 ns per strip

Per ×1: 755,021 strips (3,240 per block). Ledger fixed work: pass-1 `take_thick` 12.1 ns, construct
11.5 ns, band seal/wiring 9.3 ns = 33 ns = 24.9 ms CPU = 9.3% of the 267 ms. Constructor-first gate,
before any kernel:

- **Ceiling if erased entirely:** 24.9 ms × 4 / 10 = 10.0 ms wall: 10.6% warm, 6.9% fresh.
  Construction alone (11.5 ns): 8.7 ms CPU = 3.5 ms wall = 3.7% warm, 2.4% fresh.
- **What the producer already emits:** `push_strip` writes one 12-byte record (start, retained rank,
  width and byte) plus a 4-byte image-order entry. `induced_with` expands that into 2.39 nodes per strip
  (strips plus nonzero gap nodes, from the 233 blocks' `init_nodes / strips`), 16 B per node (24 B wide)
  and two list appends per node. The stores are the cost; a producer that wrote nodes directly would
  write ~38 B instead of 16 B and save only the read-back, unpack and two loop headers: ≲ 25% of
  11.5 ns, **≲ 0.9% of the warm decode.**
- **Why virtual nodes do not help:** elimination takes 3.54 steps per strip (bot 23.7%, top 39.3%,
  equal 37.0%) at ~21.5 ns per step on the VM, each step reading and relinking nodes; one extra
  index computation per step costs about as much as the construction saved. The permutation (image
  order) is the part that needs information and it is already emitted.
- `take_thick` (12.1 ns) is a cold outlined call for 5% of runs; halving it is 1.7% of CPU. The
  active pull-form contraction work covers the elimination side and I did not touch it.

STOP: the strip constructor has no arena-free form worth building (≤ 3.7% ceiling, ≲ 0.9% realistic).

## Prediction scorecard (frozen at `31f85f27`)

| | predicted | measured | |
|---|---|---|---|
| P1 | M/t_s in [18, 35] | 15.7 (distinct 16.9–17.1) | **missed the interval**, inside the stated miss bound [12, 45] |
| P2 | isolated visit ≤ 0.45 M | 0.53 (distinct 0.38) | missed on 233, hit on distinct |
| P3 | branch share ≥ 0.35 | 0.42 (distinct 0.57) | hit |
| P4 | tape ≤ 0.10 M; cold adds ≥ 1 ns | 0.05; +5.6 ns | hit |
| P5 | bytes ≤ 0.20 M | 0.14–0.19 (pure bytes 0.04) | hit |
| P6 | A/B ∈ [0.72, 0.85]; marginal −25% | 0.74; −27% (earlier unbalanced runs −16..−22%) | hit, marginal |
| P7 | 0.8–1.6 mispredicts, 30–50 Ir/visit | 1.64 sim, 60 Ir | **missed** (slightly over on both) |
| P8 | CRC ≤ 1 ns of the slope | 0.043 ns/B, constant at fixed n | consistent by construction, untestable here |
| P9 | fresh gain < 80% of warm gain | 98% (single thread) | **missed** |
| P10 | ≥ 25% model error; ≥ 40% mispredict; ≤ 15% copy | 65–70% control; 4% copy; model error ~40% by ratio, not reproduced | partly confirmed |

## Not done, and the registered i9 follow-up

No i9 time. The decisive missing measurement is a PMU split on the production kernel with the same
streams: `LV_ONLY=<stream> perf stat -e cycles,instructions,br_misp_retired.all_branches,
mem_load_retired.l2_miss,mem_load_retired.l3_hit taskset -c N lv_probe prog.dump warm 15` for streams
`short real sorted64 per`, default and 0.5.34 builds (`setup_worktree.py`, then the hook files here).
**Registered prediction (not run):** per visit on the i9, `real − short` shows 1.2–1.8 mispredicts
(≥ 50% of the visit's cycles at 17–20 cycles each), `sorted64 − short` shows ≤ 0.1 mispredicts and
≤ 20 cycles, and L2 misses per visit 1.5–3 on `real` against ~0 on the VM-sized ones. If the i9 visit
on the production kernel is then ≥ 22 short codes the VM ratio is wrong and the exit/re-entry and cache
terms above become the explanation; if it is ≈ 16 the 14.1 ns unit is simply stale.

Caveats: VM microarchitecture and clock differ from the i9 (the 2026-12-19 journal calls this machine
Skylake-SP; its L2 is 2 MB/core, so it behaves more like a newer core); no PMU here, so the
mispredict figures are callgrind's simulated predictor on one block (it cannot learn the period-16
pattern the CPU does) and the timing ablations; ablated streams write wrong bytes (timing only, the
production stream is byte-exact on all 233 blocks); distinct samples are 120 of ~600 blocks each.

## Round 3: the registered i9 PMU split, prepared (not run)

Owner direction: replace the stale LONG coefficient with a properly identified machine price and test
the control-flow account on the i9, with fresh-page cost accounted separately, coordinated with #3884 and
the output-memory claim. The STOP rows above stand unchanged until that evidence is read.

**What the recipe is.** `bench-long-visit-pmu-i9`
(`research/explorations/long-visit-residual/pmu-i9/`, frozen at registration commit `51d34a00`) builds the
v0.5.35 source (`de62367f`, `src/` identical to candidate `f90814c8`) in a throwaway copy with the
research hooks, captures the Open blocks of Wikidata x1 (233) and two distinct-block chunks (c00, c07;
150 evenly strided blocks each), proves every block exact in all three builds before anything is counted
(default, jcc32, and the 0.5.34 `Program::spell` kernel), then counts with `perf stat --delay=-1
--control fifo` so only the kernel bracket is measured. Seven streams differ from the real tape only in
the code tape or the per-code tables, so the kernel is the production kernel:

| stream | contrast it buys |
|---|---|
| `short` | the floor: same shorts, no visits |
| `real - short` | the visit's price, shorts cancelling exactly (replaces the 3-term fit, `corr(rows, LONG) = 0.86`) |
| `fix64 - sorted64` | pure ordering: same visits, bytes and work, branches predictable vs not |
| `real - fix64` | bytes; `real - hot` source locality |

Twelve predictions are registered with intervals and a frozen three-way rule (close and merge, name a
candidate, explanation rejected). The rule's yardstick is `Cw = 4 x 1,708,051 x (fix64 - sorted64) ns
/ 10 threads / 143.6 ms`, the warm whole-decoder ceiling of making every LONG entry and length branch
free, times the measured warm-to-fresh transfer: below 5% on x1 and both distinct chunks the research
closes and merges. This refines the one registration above (L2 misses per visit 1.0 to 3.0 as a
difference of totals rather than 1.5 to 3 per visit).

**Fresh pages.** `count-fresh` maps a new anonymous region per block repeat and brackets the first touch
inside the counted region: `cycles:k` per 4 KiB page (P10: 2,500 to 6,500, equal across streams, because
first touch follows bytes, not visits), `cycles:u` fresh minus warm of `real - short` (P11: within 10%),
minor faults, and the #3884 RFO/L2 group with its encodings, so the two records join. No provisioning
arm is repeated and the 4-thread shared-mapping effect is left to the output-memory claim; its journal
(`fresh-output-matched.md` section 10) still says the matched i9 cost is unmeasured, and this adds only
the single-thread kernel cycles per page.

**Dry run (VM, no PMU; plumbing only, nothing re-fitted).** The whole pipeline ran end to end: 306
counted runs with `perf` absent (`counts: null`, scorer verdict UNMEASURED), exactness on 233 + 150 +
150 blocks with identical CRC lines in the three builds, and a protocol test with a fake `perf` that
proves one `enable` per warm bracket and one per block repeat in the fresh bracket. Two defects found
and fixed: a chunk's cut final block makes the contiguous route panic after the complete blocks are
dumped (now tolerated, empty dumps refused), and a no-PMU host first scored as "explanation rejected"
(now UNMEASURED). The VM's own time-mode numbers (control-flow price 7 to 9 ns per visit, `Cw` 3.4 to
4.4%) are not used: a different host from the earlier rounds (2.1 GHz Xeon today) and no counters.

**Coverage that is not here.** Track P only. `spell_codes_fast` is shared with Track T
(`spell_direct_settle`, evacuation, `PageSettlement`), but evacuation (about 30.6% of codes) and the
per-tile RLE1+CRC around it are not counted; if the refreshed price moves a verdict, a Track-T
in-context capture (the distillate recorder pattern) is the follow-up. The recipe is prepared and
validated but not queued: the exploratory lane needs a queue claim on master naming the recipe, which
needs a queue-only change the authoring session may not push (`pmu-i9/QUEUE.md` has the exact claim
and row). Until the evidence is read, #3877 stays open.
