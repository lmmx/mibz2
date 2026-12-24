# Check: CD1 `claim-dead-wx` (feed item scratch-residency, candidate 1)

Independent adversarial check of [feed-feed-scratch-residency.md](feed-feed-scratch-residency.md) section 2: a no-RFO
fast-string (`rep stosb`) claim of the dead Links tail `edges[hot..m)` before wiring (W) and of the page tape eight
pages ahead of the chase (X). Build-free. My own code is `scripts/cdchk1_reprice.py` and `scripts/cdchk1_rezero.py`.
The first imports nothing from `scr_attr.py` or `scr_claim.py` and reads the inventor's `out/scr_claim.json` only to
print the comparison. The second drives the shipped-pool replay from the earlier checker's `om1chk_pool.py`, which
is not the inventor's code. Units: x1 ms = charged decoder CPU over the 233 Open blocks, `10t_direct`, 0.5.35. Bar
10.58.

## Verdict

**STOP.** The exactness and the counts are confirmed. The candidate fails on price, independently of its unmeasured
premise:

- The realistic saving is 1.5 ms x1 (range -1.6 to +5.3), about a seventh of the bar.
- Once the chase credit is restricted to the blocks the claim can act on, the ceiling is 7.8-9.7.
- The inventor's 11.9 counts the whole chase CPI pool, including blocks whose tape the shipped `record()` already
  zero-fills.
- The premise itself (does a user-mode `rep stosb` avoid the read for ownership?) is unmeasured, and 100% of the
  credit depends on it.

| | inventor | checker | class |
|---|---|---|---|
| tail lines a block, master / #3940 | 4,382 / 4,180 | **4,382 / 4,180** (1.021 M / 0.974 M x1) | PRICED (counts, reproduced) |
| tape lines touched / claimed a block | 3,626 / 3,990 | **3,626 / 3,990** | PRICED (reproduced) |
| inventor arithmetic, its parameters | 11.914 / 5.088; W 7.212 / 4.722 | **11.905 / 5.081; W 7.205 / 4.715** (my code, rounding of the call terms) | reproduced |
| traffic | -0.358 / -0.194 B/B | **-0.358 / -0.194 B/B** (reads -327.3 / -179.2 KB a block, +4.7 KB over-claim write-back) | PRICED, all of it on the premise |
| wiring credit base | 7.63 (topdown backend excess) | **7.03**, the CPI-type part (route excess 8.41 = insns 1.38 + 7.03) | PRICED (counters) |
| chase credit, ceiling | 4.80 on every block | **<= 1.18-2.45**: X acts only on the blocks whose tape `record()` did not re-zero (0.202 by L278's VM count, 0.421 in my 10-worker pool model) | PRICED / MODEL |
| residual of a claimed line | 1.0 of 7.49 ns (0.134) | **0.24 / 0.28 / 0.38**. The claimed 280 KB exceeds the 256 KiB L2, so wiring stores at L3 hits (10T L3 hop over 10T DRAM hop, atlas) | PRICED |
| no-RFO share | applied to traffic only | **also applied to the stall it removes** (0.738, the only measured analogue) | UNKNOWN (premise) |
| claim price a cold line | 1.85 ns (L280's warm 45 GB/s x 1.3) | **2.05 ns** (range 1.33-2.79). It is one L3 ownership round trip at 12-16 in flight. L280's price is a warm, one-thread VM buffer | PRICED (model on atlas latencies) |
| **ceiling, x1** | 11.91 | **7.78** (L278 re-zero share) / **9.06** (model share) / 9.66 (model share, 7.63 base). It reaches 11.52 only with no re-zero and the whole chase pool | PRICED |
| **realistic, x1** | 5.09 | **1.54** (low -1.63, high 5.28); fault-rate credit +0.87 (UNKNOWN transfer) | PRICED / UNKNOWN |
| implied price of a removed DRAM line | not stated | **30.6-36.6 cycles** (inventor realistic 55.4), against 2.7 / 6.1 / 13.4 in situ (L194) and about 3 (#3666) | PRICED |
| held-out, W, per x1-equivalent volume | 15.6 / 10.2 | **14.3 / 3.6** (per-line stall carried from x1: UNKNOWN) | PRICED / UNKNOWN |
| exactness | PROVED by liveness | **CHECKED**. I confirm it from the source; an existing test poisons all of `edges` before wiring. Two clamps and the B5 obligations are unstated (section 3) | CHECKED |
| route-bearing | not stated | **no**. At most 0.358 B/B (49% of reopen (b)'s 0.73); E2 cap 8.23 -> 8.63 (realistic) / 9.01 GB/s (ceiling) | PRICED |
| plausibility (>= bar on x1 AND held-out) | 0.4 | **0.03** (uncertainty 0.55 on the number; the verdict is robust) | - |

## 1. Reproduction (task 1)

My own count:

- W takes `4m - (hdr + 16 (init_nodes + 1))` bytes. hdr is 16 B a strip on master and 20 B on #3940.
- That `hot` is right: `nodes_most = 3 ns + 3` bounds the arena region, and elimination only removes nodes
  (`analyze.py:249` checks `sc + eq = init - fin`), so the arena never grows past `init_nodes + 1`.
- X uses `num_pages` 512 B pages (eight lines each). Each of the 96 lanes ends on a partial page, using
  E[ceil(L/32)] = 4.5 of its 8 lines.

These give the inventor's counts exactly. With the inventor's own parameters my code returns its prices to within 0.01
(the rounding of the per-call start-up term). Every number in the inventor's arithmetic therefore follows from its
inputs. The disagreements below are about those inputs.

## 2. The central premise (task 2)

**What the recorded evidence supports (MEASURED, `contended-first-touch/readback/extras.txt`, W = 10 micro, 204,777
pages):**

- **Fresh pages.** Kernel-zeroed fresh pages followed by the workers' 4 KiB `copy_nonoverlapping` read 1.05-1.06 KiB a
  page (p0 and p4500). Their user copy costs 1,053 cycles a page.
- **Populated pages.** The main thread first writes one byte a page. The same copy then reads 4.01 KiB a page and
  costs 2,133 cycles a page.
- **Only the fresh arm involves a fast string.** The populated arm's 4 KiB copy is below glibc's AVX2 `rep movsb`
  threshold (8 KiB on AVX2 parts without FSRM; the i9-10900K has none), so it measures ordinary vector stores. The
  fresh arm's only fast string is the kernel's `clear_page` (`clear_page_erms` on ERMS parts).
- **What can be concluded.** The evidence supports one statement: a kernel-mode 4 KiB fast-string zero of
  non-resident frames, stored to at once by the same core, avoided at least 74% of the read for ownership at ten
  workers.
- **The remainder is not decomposed.** The 1.05 KiB a page could be partial RFO by the fast string, or page-table,
  `struct page` and allocator traffic.

**What it does not support:**

1. User mode on reused, populated pages of the worker heap.
2. 64 KiB pieces, or the libc's memset dispatch in the safe form (glibc's ERMS memset takes `rep stosb` from 2 KiB;
   musl and other libcs do not; newer glibc adds a non-temporal path above a large threshold; the i9's libc version is
   not on record).
3. Lines that wait in the cache before use. In the micro, the user's stores hit the just-zeroed lines in L1/L2. In
   CD1-W, wiring stores the claimed lines at random over about 88 us (20.48 ms x1 / 233) after a 280 KB claim has
   pushed most of them out of the 256 KiB L2.
4. The claim's throughput at 75% DRAM utilisation with about 0.9 of the victims dirty. The measured 2.31 B/B of writes
   leave against about 2.54 B/B of lines entering: 1.80 read plus about 0.74 allocated without a read on fresh output.
5. Any CPU effect at all. The micro measures traffic; CD1's credit is a CPI-type stall.

**How much depends on it.** All of the W and X stall credit and all of the -0.19 / -0.36 B/B depend on the premise.
If the premise fails, the claim degrades into a sequential write-prefetch pass:

- traffic is unchanged;
- at the micro's measured sequential-RFO excess (1,080 cycles a page = 3.44 ns a line), the pass costs about 3.5 ms
  x1;
- it moves at most 7.03 x (1 - 0.28) = 5.1 ms of stall.

That would be a different body, unpriced and sub-bar.

## 3. Exactness, liveness and safety (task 3)

**W (CHECKED from the source, pin 10ffe9de12b6).**

- **The whole of `edges` is dead at the claim point.** `Kernel::finish` states it at `open.rs:1297`: "the image order
  and the arena are dead from here: `edges` is written over them". It also says that the first `m` rows "are all
  written below (the bands partition the retained ranks)" (`:1304-1305`), and the chase's SAFETY argument relies on
  this (`out_tail_tour.rs:987-992`).
- **A shipped test already poisons a superset of the claim.** The `Clobber::AllBeforeWire` hook (`open.rs:1298-1301`)
  writes 0xA5A5A5A5 over all of `edges` before wiring. The test `regions_dead_after_their_last_read` (`open/mux.rs:56`)
  runs it on a kernel that decoded a larger block first and requires exact output. The test drives the stock `run`
  path (plain kernel), not the production `wire_fwd_edges_aa`.
- **The production kernel by inspection.** It writes `edges[dst..dst+span]` through safe slice stores in
  `fill_fwd_overlap_branchless`, and the AA test reads only the band's own just-written first and last entries.
- **A minor correction.** The direct route's first stores are these scalar slice stores, not `wire_band_avx2`'s masked
  stores as the inventor says. The AVX2 kernel runs only when `!collect_aa`.
- **Fallback liveness.** A capture refusal after wiring rebuilds from Runs (master) or from the front (#3940). Neither
  reads `edges`, and both inputs sit in other buffers.
- **Malformed input.** A claim value of zero is an in-bounds target (`0 < m`), so the claim cannot weaken the chase's
  invariant even if the partition were ever violated.

**W, two unstated obligations.**

- **The claim must come after the growth `resize` at `open.rs:1307`.** Otherwise `m` may exceed `edges.len()`.
- **Skip blocks that take `wire_xor_edges`.** On those, the shipped code already does `edges[..m].fill(0)` (`:1828`),
  so a claim would double-zero them.

**X (CHECKED).**

- **Liveness.** Pages are taken in increasing id order from one counter (`out_tail_tour.rs:1539-1552`, and `:1668` in the const-bits twin). The pages at
  and above the frontier are therefore untaken, and the claim of page p precedes its lane's first write.
- **Readers.** Finish reads only the pages in `segments` (`program.rs:140-170`). A refused chase falls back to
  `invert_and_unrle_runs`, which rewrites `buf.pre` without reading it.
- **The clamp the inventor does not state.** `page_start(end, p + 7)` underflows when `(p + 8) x 512 > end`, so the
  claim must be clamped to `min(p + 8, max_pages)`. With `fill` that would be a panic, which is an exactness failure
  on valid input. With inline asm it would be a wild write.

**B5 (inline `rep stosb`, the fixed form).**

- Pointer and count come from a bounds-checked `&mut [u32]` / `&mut [u8]` subslice that is exclusively borrowed.
- No invalid bit patterns are possible.
- Use `inout("rdi")`, `inout("rcx")` and `in("al")`, with no `nomem` or `readonly`. `preserves_flags` is allowed.
- The direction flag is clear by the Rust asm contract.
- Gate it on `cfg(all(target_arch = "x86_64", not(miri)))`, with a `fill` fallback.
- `program.rs` is `#![forbid(unsafe_code)]`. `out_tail_tour.rs`'s module doc confines unsafe to two functions, so it
  must be amended.
- The safe form also needs a guard (`black_box`) against the optimiser removing a fill whose bytes are all
  overwritten later.

None of these is hard. Exactness does not decide the verdict.

## 4. Costs and credits the candidate missed (task 4)

- **Credit base.** The wiring pool is the CPI-type 7.03, not the topdown backend 7.63. My code computes it from
  `i9-prices.json` (`stage_counters_i9`, 10t_direct minus 10t_stream; extra instructions priced at the stream route's
  CPI). This is the base vocab/prices.md fixes: 19.13 in all, 12.10 without wiring. Even 7.03 is an inferred
  attribution:
  - the E1 and OM1 checks dropped wiring from their realistic as a possible route confound;
  - the decisive kept-destination direct run (`epoch-edge-scratch-ownership`) was never run;
  - 7.03 is self-consistent with random RFO misses: 33.7 cycles a tail line, DRAM latency over about 12 line-fill
    buffers.
- **The chase pool is mostly unreachable.** The shipped `record()` zero-fills the tape with a memset of about 278 KB
  just before the chase whenever `pre.len() < bytes` (`program.rs:117-120`). That covers 186/233 blocks on the VM
  (L278). My pool model at ten workers gives 0.579 of tape bytes (`cdchk1_rezero.py`).
  - The inventor charges the claim on 0.202 of blocks but credits 4.80 on all of them.
  - Under the premise, the re-zeroed tapes are already claimed, and they are L3-resident during the chase either way.
  - At wiring's own per-line random-RFO stall, the X credit is at most 1.28 (L278 share) or 2.66 (model share).
  - The chase's dominant memory access is the random Links read (4 B a visit). Its tape writes are 2 B a visit in
    full 64 B quanta (`write_u16_quantum32_fast`).
- **Residual.** The claim precedes wiring entirely and is larger than L2, so wiring finds the claimed lines in L3. At
  the same MLP the stall scales with latency: 21.27 / 24.55 / 33.5 ns (L3 at 1 / 2 / 4 MiB, ten threads) against
  87.83 ns (DRAM) gives 0.24 / 0.28 / 0.38, not 0.134.
- **No-RFO share on the stall.** If the claim avoids only the micro's 74% of reads, it removes only 74% of the RFO
  stall. The inventor discounts the traffic but not the stall.
- **Claim pass.** The claimed lines are cold, so each needs an ownership round trip at the L3 and a victim eviction
  (about 0.9 dirty). The victims' write-backs are the shipped ones moved earlier (traffic-neutral). The pass is serial
  before wiring, so its whole time is exposed. That is the lost overlap; the measured 7.03 is already only the exposed
  part of the shipped stall.
  - Price: 1.33-2.79 ns a line, central 2.05.
  - A throttle above that is possible if the burst of write-backs meets the IMC at 75% use. It is not priced.
- **Other small terms.**
  - The 280 KB claim stream evicts the 28 KB of bands from L2, adding about 0.05-0.2 ms of L3 reads. They are read
    sequentially, so this is small.
  - The X frontier test is about 0.035 ms (charged).
- **Fault coupling.**
  - Credit: the DRAM rate falls 1.20 GB/s (realistic) or 2.21 GB/s (ceiling). At 65 cycles a fault per GB/s (C.3,
    below the operating point) over 54,613 x1 faults, that is +0.87 / +1.60 ms x1, UNKNOWN in transfer.
  - The C.3 slope also mixes non-fault kernel time (verify-accounting s2).
  - Tax: the wall shortened by the saving costs -0.09 / -0.51.
- **The correction ladder** (each step applied on top of the previous, `cdchk1_reprice.py` s4):

  | step | WX, x1 ms |
  |---|--:|
  | inventor parameters | 5.09 |
  | + CPI-type base | 4.57 |
  | + no-RFO share on the stall | 2.77 |
  | + L3-hit residual | 2.01 |
  | + cold claim price | 1.77 |
  | + chase attribution 0.5 on the non-re-zeroed blocks | **1.54** |

- **Two price frames, same conclusion.** In the in-situ traffic frame (L194: 1.8 / 4.05 / 9.0 ms x1 per B/B), CD1's
  realistic -0.194 B/B is worth 0.35 / 0.79 / 1.75 ms, so the body is net negative (-2.2 / -1.8 / -0.8) at the central
  claim cost. Its credit implies 30.6-36.6 cycles a removed DRAM line. That is 2.3-12x L194's in-situ range and about
  10x #3666; OM1 was STOPped for needing at least 11.9. Random-store RFO lines are the costliest kind, so the stage
  frame can be higher than these averages, but only an in-situ measurement can say by how much.
- **Sub-additivity.**
  - #3940: the tail is 4,180 lines (-4.6%), and #3940's own wiring excess is unmeasured.
  - #3936 O4 puts the word tape in the links' top, covering 0.497 of the tail: CD1 x 0.503 gives 4.56 / 0.78.
  - #3936 O1 lays the tour over the dead queues, which makes X redundant.
  - OM1, at its checked 9.36 / 5.0: CD1 x 0.507 composes to 13.95 / 5.78.
  - The inventor's "18.8 / 10.9 with OM1" uses OM1's pre-check 12.73 / 8.27. That is lessons-R1's "recombination at
    stale prices".
- **Realisation.** The inventor's "x 0.67 realisation factor" was withdrawn (prices.md, route-STOP corrections:
  1.16-1.29x on the one measured point). At 1.29x, the realistic 1.54 becomes 2.0.

## 5. STOP and record matches (task 5)

| record | relation | binding cost removed? |
|---|---|---|
| E1 EvictOutput (lessons-R1 "unpriced credits") | the same credit structure: a route excess (10t_direct - 10t_stream) times an UNKNOWN attribution times an UNKNOWN mechanism factor, and its main pool (wiring) is the one E1's own check dropped as a confound | **no** |
| L194 worker-resident-decode | in-situ capacity price 1.8-9.0 ms x1 per B/B; CD1 implies 22.5-24.5 at the ceiling, 2.5-2.7x its top | no; it relies on wiring's tail being far above the average line, which is unmeasured |
| L189 (PRICING-ERROR at ~53 cycles a line), OM1 STOP (needed >= 11.9) | the inventor's realistic implies 55.4 cycles a removed line; mine 30.6 | no |
| L280 calling-thread scratch zeroing | not the same mechanism (L280 removed warm zeroing), but CD1 borrows L280's warm one-thread VM rate (45 GB/s) for cold lines at ten workers | n/a; the price is from the wrong regime |
| L151 / L153 (traffic moved earlier is evicted and refetched) | not repeated: W claims immediately before wiring, and the claimed lines stay in L3 (about 2.2 MB of machine traffic during wiring against 20 MiB). The cost is the L3-hit residual, priced | yes, by timing |
| verify_mechanisms s2 (pre-zeroing far ahead, +0.71 B/B) | not repeated: claim at the point of use | yes |
| #3936 O1-O4 | orthogonal mechanism, sub-additive (O4 halves W, O1 removes X) | n/a |
| L278 (runt re-zero, separate tape 1.014) | CD1-X is the deliberate form of L278's accidental re-zero; L278's own VM count is what caps X | n/a |
| route-STOP verification | untouched; see section 6 | - |

## 6. Route-bearing (task 6)

- **CD1 does not change the route-level conclusion.** It moves only the traffic floor, and only if the premise holds.
- **The cut is too small.** At the ceiling it removes 0.358 B/B, 49% of reopen condition (b)'s 0.73 B/B; at the
  realistic, 0.194 B/B (27%).
- **It shrinks further in composition.** It is sub-additive with the other traffic bodies (x 0.507 under OM1, x 0.503
  under O4).
- **The E2 cap rises only a little:** from 8.23 to 8.63 GB/s (realistic) or 9.01 GB/s (ceiling). 10 GB/s needs at most
  3.39 B/B, against 3.763 at the ceiling.
- **The other two conjuncts of (b) are untouched:** every CPU family at its ceiling, and a measured direct stack with c
  >= 1.05-1.15.
- **Any traffic-route value belongs to CD2.** CD2 (claim-dead-all) is the form whose ceiling crosses 0.73 B/B. It
  shares this premise, and the corrected cold-line claim price (2.05 ns, not 1.85) worsens its sequential regions.

## 7. Plausibility and the next action (task 7)

- **Plausibility 0.03** that a body of this shape saves the bar on x1 and on held-out.
  - The x1 realistic upper bracket is 5.3, or 6.2 with the UNKNOWN fault credit.
  - The ceiling is 7.8-9.7 at a re-zero share consistent with the claim's own count.
  - It exceeds the bar (11.5) only if no tape is ever re-zeroed and the whole chase CPI pool is tape RFO.
  - On held-out the W ceiling is 14.3 and the realistic 3.6.
- **Uncertainty 0.55** on the realistic number. The verdict is not sensitive to it: no setting of the UNKNOWN factors
  inside their recorded ranges reaches the bar at realistic prices (section 8 of the script: the wiring pool would
  have to be at least 8.55 ms of removable stall, against 7.03).
- **Next action: none for CD1.** The STOP holds at the realistic upper bracket and at a self-consistent ceiling
  without any measurement.
- **For the route's traffic floor** (CD2's premise, shared), the single cheapest decisive step would be one added arm
  in the existing `contended-first-touch` W = 10 micro:
  - populated pages, each claimed by a user-mode `rep stosb` (4 KiB, and a 64 KiB-piece variant) immediately before
    the same copy;
  - kill if IMC reads exceed 2.0 KiB a page.
  - It is an i9 run. Under the owner's conclusion instruction it is recorded here as a handoff only and is not
    requested.
- **Holds, if ever reopened.** The edits would touch the unheld cards `hot-loop-chain-wiring` (`open.rs` wiring call
  site) and `hot-loop-chain-spelling-production` (`out_tail_tour.rs` `chase_pages`). The `hot` computation reads
  `hdr_words`, which #3940 (held: Pass 1, run records, `ret_start`) changes to 5 ns.

## Witness

```
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/cdchk1_rezero.py
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/cdchk1_reprice.py   # after the line above
```

Inputs:

- `research/cost-map/results/block-costs.tsv` (233 Open x1);
- `research/cost-map/results/i9-prices.json` (`stage_counters_i9` default, #3718; `atlas_primitives` 10-thread
  latencies, distillate-i9 L3 curve);
- `map/census-data/results/distinct-s20-blocks.tsv` (142 held-out blocks);
- `research/cost-map/results/stage-times-vm.tsv` (through `om1chk_pool.load_blocks`, for the schedule shape only);
- the pinned source `/home/user/scratch/pic/base/src` (10ffe9de12b6) for sections 3-4.

Outputs: `out/cdchk1_rezero.json` and `out/cdchk1_reprice.json`. Key lines:

```
workers  4 window 16: Buffers 12, Open 932: full re-zero 486 (0.521), partial 155, none 291 (fresh Buffers 9); zeroed share of tape bytes 0.549
workers 10 window 40: Buffers 28, Open 932: full re-zero 497 (0.533), partial 157, none 278 (fresh Buffers 17); zeroed share of tape bytes 0.579
L278 (VM, 4 workers, measured by counting): 186 of 233 x1 blocks = 0.798

== 1. counts (my code; block-costs.tsv, 233 Open x1)
  master: W tail lines a block 4382 (x1 1.021 M); X tape touched 3626, claimed 3990 a block; page takes x1 115382
  pr3940: W tail lines a block 4180 (x1 0.974 M); X tape touched 3626, claimed 3990 a block; page takes x1 115382
== 2. credit base (i9-prices.json stage_counters_i9 default, 10t_direct - 10t_stream; x1 ms)
  wiring: route excess 8.41 = insns 1.38 + CPI-type 7.03
  chase_or_walk: route excess 5.52 = insns 0.72 + CPI-type 4.80
== 3. reproduction of the inventor's numbers (its parameters, my code)
  ceil       mine   11.905   inventor   11.914
  real       mine    5.081   inventor    5.088
  W_ceil     mine    7.205   inventor    7.212
  W_real     mine    4.715   inventor    4.722
  dBpB_ceil  mine   -0.358   inventor   -0.358
  dBpB_real  mine   -0.194   inventor   -0.194
  internal inconsistency: the X claim (and its cost) acts on (1 - 186/233) = 0.202 of blocks, but the ceiling credits the whole chase CPI pool 4.80
== 4. corrected pricing (x1 ms)
  residual of a claimed line stored at an L3 hit (10T L3 hop / 10T DRAM hop): 0.242 / 0.280 / 0.381 (inventor 1/7.49 = 0.134)
  claim price a cold line (ownership round trip at L3, 16-12 in flight): floor 0.41, lo 1.33, c 2.05, hi 2.79 ns
  ceiling, CPI base 7.03, L278 re-zero, X per-line        W   6.61  X   1.18  WX   7.78
  ceiling, CPI base 7.03, model re-zero, X per-line       W   6.61  X   2.45  WX   9.06
  ceiling, backend 7.63, model re-zero, X per-line        W   7.20  X   2.45  WX   9.66
  ceiling, backend 7.63, no re-zero, whole chase pool     W   7.20  X   4.31  WX  11.52
  realistic central                                       W   1.64  X  -0.10  WX   1.54   (stall  4.08 - claim 2.54)
  realistic high                                          W   3.96  X   1.32  WX   5.28
  realistic low (wiring half route confound)              W  -1.25  X  -0.38  WX  -1.63
== 5. implied price per removed DRAM line (cycles at 4.9 GHz)
  inventor W ceiling (7.63) 36.6; CPI-type W ceiling (7.03) 33.7; inventor realistic 55.4; checker realistic 30.6
  traffic-price frame: realistic -0.194 B/B -> credit 0.35 / 0.79 / 1.75; net -2.19 / -1.75 / -0.79
== 6. fault-rate coupling, traffic and the route
  ceiling   dB/B -0.358: fault credit +1.60 (UNKNOWN), tax -0.51; E2 4.121 -> 3.763 B/B, 93.1 ms = 9.01 GB/s cap; 49% of 0.73
  realistic dB/B -0.194: fault credit +0.87 (UNKNOWN), tax -0.09; E2 4.121 -> 3.927 B/B, 97.2 ms = 8.63 GB/s cap; 27% of 0.73
  under OM1 checked: CD1 x 0.507: 4.59 / 0.78; with OM1: 13.95 / 5.78
== 7. held-out: tail 9497 lines a block; W per x1-equivalent volume: ceiling 14.34, realistic 3.58
== 8. the wiring pool would have to be >= 8.55 ms x1 of removable stall (whole 10T-direct wiring backend 9.84, 1.33 of it at one thread)
```

The pool model is a MODEL. At four workers it gives 0.549 of tape bytes re-zeroed against L278's measured 0.798, so
it under-counts truncation paths. The ten-worker share is therefore likely higher than 0.579, which only lowers X.
