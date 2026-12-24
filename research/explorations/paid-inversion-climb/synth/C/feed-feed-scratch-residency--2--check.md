# Check 2: CD2 `claim-dead-all` (feed-feed-scratch-residency, candidate 2)

This is an independent adversarial check of [feed-feed-scratch-residency.md](feed-feed-scratch-residency.md) section 3,
CD2 `ClaimDead-all`. CD2 makes one fast-string store pass ("claim") over every stored-first scratch region: W (the Links
tail), X (page tape), E (arena and word tape), H (Syms), M (Runs and bitmaps) and T (ThinQ chunks), each just before
the stage that first stores into it.

The check is build-free. My own code is `scripts/cdchk2_price.py`. It imports nothing from the inventor's
`scr_attr.py` or `scr_claim.py` and reads their outputs only to compare. The previous checker left no notes, because
no `--2--check.md` existed. Units: ms x1, the charged decoder CPU over the 233 Open blocks on route `10t_direct` at
0.5.35; bar 10.58.

## Verdict: STOP (key `claim-dead-all`)

The counts and the arithmetic reproduce exactly. The central premise has not been measured, and every other binding
cost cuts against CD2:

- **The premise is unmeasured.** CD2 assumes that a user-mode `rep stosb` takes a dead line without reading it. All of
  the traffic credit depends on this, and so does nearly all of the CPU credit.
- **The CPU result is below the bar on every price.** The corrected ceiling is 10.8-12.6 ms x1 (12.8 at the
  unsupported no-read share 1.0), and only at
  attribution 1 everywhere with the claim at the L1 store-port floor. The corrected realistic is -1.4 to -4.7, with a
  range of -5.7 to +1.6. On the #3940 head the ceiling is 9.1-9.4.
- **The added regions lose CPU on their own.** Every region that CD2 adds to CD1 (E, H, M, T and X) is net negative at
  realistic prices.
- **Even a free claim falls short.** With a zero-cost claim the realistic stall removed is 6.3-9.6 ms x1, below the
  bar, so no outcome of the premise's micro can carry CD2 to the bar.
- **The traffic form does not reopen the route.** It can lower the E2 traffic floor, but not the route-level
  conclusion (section 7).

| | inventor | checker | class |
|---|---|---|---|
| dead lines a block, W / X / E / H / M | 4,382 / 3,626 (805 claimed) / 4,146 / 1,675 / 2,608 | 4,381 (inward line rounding) / same / same / same / same | PRICED (counts) |
| T rule: cover / over-claim | 0.721 / 0.115 | **0.7208 / 0.1145** by my own replay of `outq.rs` push on all 16 captures; 0.680 / 0.123 on the 8 x1 captures alone | PRICED (replay) |
| inventor's arithmetic | 17.02 / 1.18 ms x1; -1.109 / -0.588 B/B; #3940 15.89 / 2.12; -0.911 / -0.481 | **reproduced exactly** (section 1) | - |
| central premise: a user-mode claim skips the read | no-read share 1.0 at the ceiling, 0.738 realistic | **UNMEASURED.** The only analog is the kernel's `clear_page` on fresh 4 KiB pages at CPL0. It avoids 0.731-0.786 of the reads, never 1.0 | UNKNOWN |
| ceiling, master | 17.02 | **10.8-12.6** (12.8 at the unsupported no-read share 1.0) | PRICED x attribution 1 |
| realistic, master | 1.18 | **-1.4 to -4.7** central (range -5.7 to +1.6) | PRICED; cold claim price UNKNOWN |
| #3940 head, ceiling / realistic | 15.89 / 2.12 | **9.1-9.4 / -1.5** (pass 1 is gone under #3940, so T's credit is void) | PRICED |
| realistic increment of each added region | the regions are "kept for traffic" | X -0.29, E -1.74, H -0.51, M -0.79, T -0.90 | PRICED |
| implied price of a removed DRAM line | not stated | **24.4** (ceiling) and 21.8 (realistic) cycles; 19.9 for the sequential regions. L194 measures 2.7 / 6.1 / 13.4 and #3666 about 3 | PRICED |
| traffic, ceiling / realistic | -1.109 / -0.588 B/B | **-0.808** (at the measured analog) / -0.589; on top of #3936 O1-O4, -0.36 to -0.50 / -0.26 to -0.37 | PRICED x UNKNOWN premise |
| E2 wall floor, ceiling / realistic | 74.5 / 87.4 ms | **82.0** / 87.4 ms | PRICED |
| exactness | PROVED by liveness | **CHECKED** by inspection on every fallback path. "Stored-first" is false for the word tape, but the over-read is harmless (section 3) | CHECKED |
| route bearing | "the cut every 10 GB/s composition needs" | **traffic floor only**; reopen condition (b) is unchanged | - |
| plausibility (at least the bar on x1 and held-out) | 0.2 | **0.02** (uncertainty 0.7) | - |

## 1. Reproduction (task 1)

**Counts** (`cdchk2_price.py` section 1). I wrote my own formulas over `block-costs.tsv`.

- **W.** The tail is `[16 ns + 16 (init_nodes + 1), 4m)`, rounded inward to full lines. That gives 4,381 lines a
  block; the inventor rounds up and gets 4,382.
  - `final_nodes <= init_nodes` holds on all 233 blocks. The arena never grows past its build, so `[hot, 4m)` is first
    stored by wiring.
- **E, H, M.** These reproduce exactly.
- **X.** I took the inventor's tape count without re-deriving the chase's page accounting. X's whole realistic
  increment is -0.29 ms x1 and -0.023 B/B, so an error there cannot change the verdict.
- **T.** My own replay of the shipped `QueuesOf<1008, 1024>::push`:
  - Inputs: HAS_GUARD, initial fill `OVF_BIT | C`, the fast path's 32 B store at `2f`, and `push_slow` in steps of 4
    ranks with epoch cuts.
  - Result: 3,804 chunks and 90,025 touched lines, with cover 0.7208 and over-claim 0.1145. This is the inventor's
    figure to four digits.
  - On the x1 captures alone the result is 0.680 / 0.123. The inventor's T price mixes in the dev blocks, whose figure
    is 0.748.

**Arithmetic** (section 4). With the inventor's inputs, my implementation gives:

- master WXEHTM: ceiling 17.02, realistic 1.17, -1.109 / -0.588 B/B, realistic claim cost 8.00;
- #3940 WXEHT: 15.89 / 2.12, -0.911 / -0.481.

All of these equal the inventor's figures.

**What is not PRICED.** The realistic's attribution factors (wiring 1.0, chase 0.2, induction 0.3, pass 1 0.5,
MTF 0.3) and residuals (1.0 / 7.49 ns, 0.2, 0.3) are not in `vocab/prices.md` and come from no measurement. The claim
prices themselves are a different case:

- the realistic claim price is L280's warm 45 GB/s (stops-c L280), not a cold-line price;
- the ceiling's no-read share of 1.0 has no source.

So the inventor's realistic is a route excess multiplied by UNKNOWN factors. That is the credit form lessons-R1 rejects
(E1). My own numbers in section 5 replace those factors with recorded in-situ prices wherever one exists.

## 2. The central premise (task 2)

**What the recorded evidence supports.** All of this is MEASURED, from bundle
`origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz` (sha256 `6239a09c...50fed8`), read with `git show`
and parsed by my own code (section 3 of the output).

- **Fresh pages are read far less than populated ones.**
  - The fault path zeroes a fresh page in the kernel's `clear_page`, then the user's stores follow at once. Such
    pages read 0.85-1.08 KiB from DRAM per 4 KiB page.
  - Pages populated beforehand read 3.96-4.02 KiB.
  - This holds at W = 1, 4 and 10, for shared and separate mappings, paced and unpaced.
  - The avoided share is **0.731-0.786**, and 0.731-0.739 at W = 10.
- **Ownership is requested without the data.**
  - The fresh arm counts 59-64 L2 RFO misses a page, about one a line, yet only 13.5-17.2 lines a page come from
    DRAM.
  - The populated arm shows 21-37 demand L2 RFO misses, with the L2 streamer's ownership prefetches covering the
    rest, and reads all 64 lines.
- **The following stores are cheaper but not free.** After the kernel's claim the user's stores still cost
  1,013-1,053 cycles a page, about 16 a line. On populated pages they cost 1,379 at W = 1 and 2,133 at W = 10
  (`extras.txt`, spin removed). So the claimed lines are not L1-hot when the next stores arrive.
- **In situ, the scratch's RFOs are of the right order.** The call makes 131.1 demand offcore RFOs per 4 KiB output
  page, against 70.9 in the fresh micro. That leaves about 13,200 scratch RFOs a block, of the order of the 16,400
  dead lines a block that #3936's replay fetches from DRAM.

**What it does not support.**

1. **User mode (CPL3).** This is plausible, because fast-string operation is not ring-specific, but no record
   measures it.
2. **Ranges other than one aligned 4 KiB page.**
   - W is claimed in pieces of up to 64 KiB.
   - E, H, M and X are claimed in 4 KiB steps, wherever the region happens to sit.
   - T claims 2 KiB chunks, which is below the measured size. Their line alignment is that of the work area.
3. **A gap between the claim and the first store.**
   - In the kernel case the stores follow within the same page.
   - W's 280 KB tail claim is larger than the 256 KiB L2. Most claimed lines are therefore in L3 when wiring's random
     band stores arrive, and they still pay an L3-hit RFO.
   - The inventor puts that residual at 1.0 ns of 7.49. The ten-thread L3/DRAM latency ratio is 0.28
     (`rand_hop_l3_2m` / `rand_hop_dram_64m`).
4. **The claim's own cost on DRAM-cold lines.**
   - The bundle's kernel profile resolved no symbols (Q9 N/A). So `clear_page`'s share of the 3,511 kernel cycles a
     fault (W = 1), or 4,214-6,374 (W = 10), is unknown.
   - Measured user-mode zero-fill prices are 1.42 ns a line warm (L280) and 2.88 ns for one-thread re-zeroing
     (`pass1_out_zero_byte`).
   - A fill-buffer bound gives 2.05 ns: 12 line-fill buffers held for one ten-thread L3 round trip.
5. **Whether the 1.05 KiB residual would also apply to a user claim.** That residual cannot be split between:
   - the clear's own partial reads and prefetcher reads, which a user claim would also pay;
   - the fault path's metadata reads, which it would not.

   The ceiling's no-read share of 1.0 is therefore unsupported; 0.739 is the measured analog.
6. **The populated arm is only inferred to use ordinary stores.**
   - Its stores are glibc `memcpy` calls of 4,096 B pieces (`ft_probe.rs:320`).
   - On this AVX2 part without FSRM, glibc's rep-movsb threshold is at least 4,096 and the comparison is strict, so
     the copy takes the vector loop: ordinary stores.
   - The bundle does not record the glibc version, so this is inference. Had that arm used `rep movsb`, the micro
     would contradict the premise.
7. **No in-situ isolation.** The shipped `record()` re-zero of the page tape on 186/233 blocks is a user-mode memset,
   counted on the VM (L278). No bundle toggles it.

**How much of the credit depends on it.**

- **Traffic: 100%.** Without the no-read path, a claimed line is still read for ownership. CD2's dB/B would then be
  +0.042, the over-claim write-backs alone.
- **CPU for E, H, M, T and X: 100%.** Their RFOs are already prefetched, so a claim that still reads the line only
  adds a pass.
- **CPU for W: all but one UNKNOWN effect.** A sequential pass that still read the lines would turn about 4,400 random
  RFO misses a block into one prefetched stream. W is 5.5-6.1 of the 7.4-8.0 ms realistic stall credit.

## 3. Exactness, liveness and safety (task 3)

I traced every fallback and refusal path that can read a claimed byte before the claiming stage stores it. The source
is pinned at `10ffe9de12b6` (`/home/user/scratch/pic/base/src`).

| region | stored by | read before its store, on any path? | fallback and refusal paths | verdict |
|---|---|---|---|---|
| W `edges[hot..m)` | `wire_fwd_edges_aa`, which calls `queue.wire` per band. The bands tile `[0, m)`: the inventor's tiling witness, rerun, gives 16/16 | No. The AA test reads `edges[dst]` and `edges[dst+span-1]` only after `queue.wire` has written them (`open.rs:2155-2158`) | A capture refusal after wiring reads Runs (master) or re-runs the front (#3940), never `edges`. If `try_walk` fails, the fallback walk reads `edges[..m]` after wiring has written it | CHECKED |
| X page tape | the chase's records | No. Page ids are allocated monotonically (`next_page.push`, `out_tail_tour.rs:1545,1674`). `page_start(n, p) = n - (p+1)*512`, so the tape grows downward | If `try_walk` fails, `lanes::walk` / `walk_slices` write the output directly and the tape is dead | CHECKED, with one obligation: the claim must never cover a page already taken. The inventor's "at `page_start(n, p + 7)`" covers page p itself, which is safe only before p's first write |
| E arena | `FlatSliceElim`, nodes 0..init | No | If `FlatSlice::create` refuses (limit < 4096) or the tape overflows, `induced_inline_short` runs on `self.spelling` and rebuilds the arena; the claimed lines are dead | CHECKED. The claim must start at `hdr_words` (5 ns on #3940). On that route `[0, 3ns)` is the retained-rank refusal state that `induced_rank_edges` leaves intact |
| E word tape `out[outq_end..]` | `FlatSlice::put` appends | **Yes, but harmlessly.** `put` reads `v[a..a+16]` and `v[b..b+16]` (INLINE), up to 15 B past `stop` (`out_scratch_flat.rs:90-106`). It reads claimed bytes that are not yet written. Those bytes land only beyond the new word's length and never become content | as above | CHECKED (value-irrelevant). The inventor's "stored-first" claim is false for the tape. The soft frontier "off the existing bound test" must keep `fail` exactly when `stop > hard limit` |
| H Syms | `extend_from_slice`, once per decoded chunk (`block.rs:95`) | No. MTF reads only `[0, m)` (`runs.rs:1099-1180`) | A Huffman error is a block error. On #3940, the insurance path reads the current block's Syms after they are written | CHECKED. The frontier test belongs at `append_chunk` |
| M Runs and bitmaps | raw stores into reserved capacity (`front_avx2_u8`). Its two trailing zero words are written every block | No | A capture refusal reads `s.runs`, written at M. If `front*` returns None, the scalar front rewrites them | CHECKED |
| T ThinQ chunk | push: the fast path stores 32 B at `2f`, which stays inside the 2,048 B stride; or `push_slow` | No. Holes are never read, and the chunk links live in `spill.next`, not in the chunk | Past the limit, `over` is set and no further chunk is taken. Overflow chunks live in `spill.ovf`, which `resize(need, 0)` already zeroes as it grows | CHECKED. The claim must use `chunk_mut(id)` (both cases) |

**State the claim adds** (the lessons-R1 stale-state check): the X frontier, the "record() re-zeroed" flag, E's soft
limit, and the H and M frontiers. A stale frontier can only miss a claim or repeat one over pages not yet taken. It can
never write into live bytes, provided every claim is clamped to the range from the current append or take point to the
region's end. With that clamp, exactness does not depend on resetting the frontiers.

**Malformed input.**

- The claims are value-irrelevant.
- Their bounds come from validated counts (`m`, `ns`, `init_nodes`, `num_pages`) and must be clamped to the slice's
  length or to the Vec's spare capacity. A bounds panic would change malformed-input behaviour, so the safe `fill`
  form needs explicit `min()` clamps.
- The work stays proportional to the block's own regions, so there is no new complexity exposure.

**B5 obligations of an inline `rep stosb`.**

1. **Provenance.** Take the pointer from a `&mut [u8]`, or from `spare_capacity_mut()` as
   `&mut [MaybeUninit<u8>]`, covering exactly the claimed range. No other reference to that range may be live during
   the asm.
2. **Bounds.** Use checked arithmetic, with `len <= slice.len()`. Never extend into a live neighbour: the hdr, the
   ThinQ chunks below `outq_end`, the previous chunk's stride, or pages already taken.
3. **Initialisation.** Write zeros through MaybeUninit for spare capacity. Never call `set_len` over claimed bytes
   unless the all-zero pattern is valid for the element type. It is valid for u8/u16/u32 and for the POD `Narrow`
   node; `Wide` nodes must be confirmed.
4. **asm! contract.** Use `inout("rdi")`, `inout("rcx")` and `in("al") 0u8`, with `options(nostack, preserves_flags)`
   and without `nomem` or `readonly`. DF = 0 is guaranteed on entry.
5. **Gating.** Use `cfg(target_arch = "x86_64")` with a runtime ERMS check, and a safe `ptr::write_bytes` / `fill`
   path elsewhere and under Miri, which cannot run inline asm. The asm path is therefore not Miri-covered, so B5 needs:
   - a poison differential: fill 0xA5 in a test build and require identical output with and without the claim, on the
     16 captures and on the malformed corpora;
   - an ASan or valgrind run.
6. **libc dispatch (the safe form).** glibc's memset takes `rep stosb` from 2 KiB upward. Later glibc takes
   non-temporal stores above its threshold, which would push the lines out of cache and double the traffic.
   - The 64 KiB piece cap guards against this; the asm form removes the dependence.
   - On other microarchitectures (AMD), large `rep stos` can stream past the cache. That is a performance risk, not a
     correctness one.

## 4. Costs the inventor missed or mispriced (task 4)

| item | inventor | checker | effect (ms x1, master) |
|---|---|---|---|
| chase credit for X | the full 4.80 CPI excess, while the claim runs on 47/233 blocks (`record()` already re-zeroes the rest) | 4.80 x 47/233 = 0.97 | ceiling -3.83 |
| credit base for wiring | 7.63 backend | 7.03, the CPI-type part. The base is 19.13, or 12.10 without wiring | ceiling -0.60 |
| CPI confound | none | Run metadata alone costs 3.4 ms of induction and 7 ms of wiring on the VM, with no capacity traffic possible (OM1 check s2). This is UNKNOWN, and it is why the realistic base drops wiring | not subtracted |
| ceiling no-read share | 1.0 | 0.739, the measured analog | traffic -1.109 -> -0.808 B/B |
| credit for the sequential regions | CPI excess at attribution 1, implying 19.9 cycles a removed line | the in-situ price of a removed line: L194 2.7 / 6.1 / 13.4 cycles, #3666 about 3 | ceiling -1.79 at L194's top, more at central |
| W residual at an L3 hit | 1.0 / 7.49 = 0.134 | 0.28, the ten-thread latency ratio | realistic -0.60 (W at 7.63) |
| cold claim price | 1.42 x 1.3 = 1.85 ns, L280's warm zero-fill | 2.05 (fill-buffer bound) to 2.88 (measured one-thread user re-zero) | realistic -0.8 to -4.0 |
| lost overlap | inside the price | Shipped sequential RFOs overlap compute; the claim is a separate burst whose victim write-backs are exposed. It is inside a standalone measured price | - |
| L2 pollution by W's 280 KB claim | 0 | It evicts the bands and the warm Links head from the 256 KiB L2 before wiring reads them. UNKNOWN, at most about 0.5 | not in the numbers |
| frontier tests for H and M | 0 | one compare per decoded chunk (H) and per 64-symbol word in `front`'s pass 2 (M); at most about 0.2 | not in the numbers |
| fault coupling | 4.47 ms x1 per B/B, not credited | 4.47-10.85 per B/B (65-158 cycles a fault per GB/s): **2.6-6.4** realistic and 3.6-8.8 at the ceiling. UNKNOWN transfer, not credited. Even its top leaves the realistic far below the bar | shown |
| overlap with #3936 O1-O4 | not composed | the overlays cover the same regions (tour over queues, symbols, records, tape in the links' top); CD2 keeps 0.44-0.62 of its traffic | traffic |
| overlap with OM1 (STOP, kept) | x 0.507 | x 0.51-0.73 (removal 0.27-0.49, OM1 check s3) | traffic |
| #3940 | T credited with pass 1's 3.29 | pass 1 is gone under #3940 (w-feed-w-composition.md:275), so T's credit is void and M is absent | #3940 ceiling 15.89 -> 9.08-9.38 |

## 5. Corrected savings (ms x1, master unless marked)

| case | net | stall removed | claim cost | dB/B |
|---|--:|--:|--:|--:|
| C0 own counts, inventor's inputs | 17.01 | 18.81 | 1.80 | -1.109 |
| C1 X credited on claimable blocks only | 13.18 | 14.98 | 1.80 | -1.109 |
| C2 CPI-type base | **12.58** | 14.38 | 1.80 | -1.109 |
| C3 traffic at the measured no-read share | 12.58 | 14.38 | 1.80 | **-0.808** |
| C4 sequential regions per removed line at L194's top | **10.79** | 12.59 | 1.80 | -0.808 |
| C2' #3940 WXEHT, T void / C2'' WXEH | **9.08 / 9.38** | 10.54 | 1.46 / 1.17 | -0.911 / -0.753 |
| R0 inventor attribution, CPI base, X corrected | 0.04 | 8.04 | 8.00 | -0.589 |
| R2 W at 7.63 with 0.28 residual, sequential regions at L194 central | -0.63 | 7.37 | 8.00 | -0.589 |
| **R3 cold claim at 2.88 ns (R3' at 2.05 ns)** | **-4.66 (-1.40)** | 7.37 | 12.03 (8.77) | -0.589 |
| R3 range: L194 low with 2.88 ns / L194 top with 1.85 ns | -5.70 / +1.62 | 6.33 / 9.62 | 12.03 / 8.00 | -0.589 |
| R3 #3940 WXEH | -1.46 | 6.54 | 8.00 | -0.409 |

- **A sequential claim breaks even only near the store-port floor** (section 6 of the output). For E, H, M, T or X to
  pay, a cold claim must cost less than the in-situ value of the line it removes, scaled by the miss and no-read
  shares (0.742 x 0.739):
  - 0.68 ns a line at L194's central price;
  - 1.50 ns at its top;
  - 0.34 ns at #3666's price.

  Even warm zero-fill measures 1.42 ns, so these claims lose CPU at every realistic combination. They pay only if every
  claimed line was a DRAM miss and the removed line is worth the top of L194's range. This is per line and
  independent of volume, so it holds on the held-out blocks too.
- **W carries the body.** Its 7.63 ms over 1.021 M tail lines is 36.6 cycles a line. That price fits random stores
  whose ownership reads cannot be prefetched, and it is a direct counter attribution, which is CD1's case.
  - Everything CD2 adds to CD1 is net negative at realistic prices: X -0.29, E -1.74, H -0.51, M -0.79, T -0.90, so
    -4.2 together.
  - CD2's realistic is therefore CD1's less about 4.
- **Even a free claim falls short.** With the claim at zero cost, the realistic stall removed is 6.3-9.6. It does not
  reach the bar on any recorded price.

## 6. STOPs repeated without removing the binding cost (task 5)

- **L280 (SHARE + MODEL).** Zero-filling lines whose store cost is already hidden is pure cost.
  - E, H, M, T and X are sequential, and their RFOs are prefetched. Each claim is net negative, as L280 found.
  - CD2 relabels the loss as a purchase of traffic, but that traffic's in-situ CPU value is the per-line price above.
- **L194 and L189 (PRICING-ERROR, as restated in OM1 check s4).** The CPU credit implies 20-24 cycles a removed line,
  against 2.7-13.4 in situ and about 3 in #3666.
- **E1 (lessons-R1, "unpriced credits").** The credit is a route excess multiplied by UNKNOWN factors: attribution,
  residual and the user-mode no-read share. No measured in-situ traffic price or oracle supports it. This is the same
  form.
- **#3936 O1-O4.** CD2 competes for the same dead fetches: same regions, sub-additive. It does not remove their binding.
  Their i9 runs were queued, and none is recorded here.
- **L151 / L153 (DRAM).**
  - CD2 does not repeat these, since it lowers reads.
  - Its over-claim adds 38 KB a block of write-backs (+0.042 B/B).
  - Allocating whole regions ahead of use raises L3 occupancy during the stage. That effect is UNKNOWN and small.
- **L131 / L254 (non-temporal stores).** CD2 does not repeat these, provided no piece reaches a non-temporal memset
  (section 3, item 6).
- **Route verification.** CD2 does not change it (section 7).

## 7. Route bearing (task 6)

**Traffic floor only.**

**CD2's own cut.**

- At its ceiling (miss share 1, no-read share 0.739, the measured analog), CD2 cuts **0.808 B/B**. The E2 floor falls
  from 102.0 to 82.0 ms, just under the 83.9 ms of 10 GB/s at 100% sustained. At 85% sustained it would need 1.24 B/B,
  so it fails there.
- The realistic cut is 0.589 B/B, an 87.4 ms floor.
- For CD2 alone to reach 0.73, the product of the miss share and the no-read share must be at least 0.671. At the
  measured no-read share that means a miss share of at least 0.908, against the replay's 0.742.

**CD2 on top of the other residency bodies.** Reopen condition (b) counts every family at its ceiling, so CD2's
increment is what matters:

| base | ceiling | realistic |
|---|---|---|
| #3936's overlays | 0.36-0.50 B/B | 0.26-0.37 B/B |
| OM1 | 0.41-0.59 B/B | 0.30-0.43 B/B |

Together with #3936 the union of cuts could pass 0.73 at ceilings. Both premises are unmeasured.

**Reopen (b) also needs a CPU condition, and CD2 does not meet it.** Condition (b) needs a measured direct stack with
c >= 1.07-1.38 and every non-visit family at its ceiling, besides the traffic cut.

- CD2's CPU ceiling (9.1-12.8) lies inside the CPI-type base of 19.13 that the output-memory family already carries in
  the ceiling sum (E1 at 17.99, composed). CD2 therefore adds nothing to the CPU side.
- The CPU closure holds even with E2 lifted: lifting E2 buys only 0.8-8.5 ms x1 (verify-mechanisms s5).

**So CD2 can lower the traffic floor (E2), not change the route-level STOP.** This is a limit of the examined
mechanism at its recorded prices, not a general impossibility. A user-mode claim that is measured at the kernel's
no-read share and close to the store-port price would make the E2 part of the closure open again. It would not open
the CPU part.

## 8. Plausibility, uncertainty, next action (task 7)

**Plausibility 0.02, uncertainty 0.7.** To reach the bar on x1, CD2 would need all of the following at once:

- the claim at or near the L1 store-port floor on DRAM-cold lines (physically implausible; warm zero-fill is 3.5x
  that);
- every claimed line a DRAM miss;
- the entire CPI-type excess attributable to dead-line RFOs;
- the user-mode premise to hold.

Even then, held-out is unproven for W, and the per-line argument closes it for the other regions.

**The cheapest decisive next action is one added arm in the existing `contended-first-touch` micro on the i9.**

- **What it measures.** On populated pages, a user-mode `rep stosb` of each 4 KiB page, followed by the same copies,
  at W = 1 and 10, reading IMC bytes a page and user cycles a page.
- **When to kill CD2's traffic form:**
  - if the reads exceed 1.1 KiB a page at W = 10;
  - if the claim costs more than 0.68 ns a line at W = 10 (the sequential regions' central break-even; L280's warm
    1.42 already exceeds it, so expect a kill);
  - or if CD2's cut on top of #3936's measured overlays leaves the stack short of 0.73 B/B.
- **This campaign may not request the i9 now.** Record the arm in the decision note as the open premise. No build-free
  step can decide it. For the CPU bar, stop now: no outcome of the arm lifts CD2's realistic to the bar.

## Witness

```
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/cdchk2_price.py     # about 1 s, read-only
# the inventor's Links tiling witness, rerun unchanged:
cd research/explorations/paid-inversion-climb/synth/C/scripts && python3 -I -c "import sys; sys.path[:0]=['.','../../../captures']; import scr_claim; t=scr_claim.tiling_check(); print(sum(x['tiles'] for x in t),'of',len(t))"
16 of 16
```

Output of `cdchk2_price.py`:

```
== 1. region counts (own formulas, 233 Open x1 blocks; means a block)
  [master] W touch 4381 claim 4381; X touch 3626 claim 805; E touch 4146 claim 4178; H touch 1675 claim 1707; M touch 2608 claim 2640
  [pr3940] W touch 4178 claim 4178; X touch 3626 claim 805; E touch 4146 claim 4178; H touch 1675 claim 1707

== 2. own ThinQ replay (16 captures), chunk-at-take rule 'the byte already had a chunk'
  x1 : chunks 1596, touched lines 36158, cover 0.6797, over-claim 0.1230, touched lines a retained row 0.03220
  dev: chunks 2208, touched lines 53867, cover 0.7484, over-claim 0.1089, touched lines a retained row 0.03210
  all: chunks 3804, touched lines 90025, cover 0.7208, over-claim 0.1145, touched lines a retained row 0.03214
  inventor: cover 0.7208, over-claim 0.1145 (all 16)

== 3. the only measured fast-string claim on this i9 (kernel clear_page on fresh pages; bundle sha256 ok)
  W= 1 shared   p0   : reads fresh 0.85 / populated 3.96 KiB a page -> avoided share 0.786; L2 RFO misses a page fresh 59.0 / populated 21.3; IMC read lines a page fresh 13.5
  W= 1 shared   p4500: reads fresh 0.94 / populated 4.02 KiB a page -> avoided share 0.766; L2 RFO misses a page fresh 59.2 / populated 20.9; IMC read lines a page fresh 15.0
  W= 1 separate p0   : reads fresh 0.90 / populated 3.98 KiB a page -> avoided share 0.775; L2 RFO misses a page fresh 59.6 / populated 21.1; IMC read lines a page fresh 14.3
  W= 1 separate p4500: reads fresh 0.98 / populated 4.02 KiB a page -> avoided share 0.757; L2 RFO misses a page fresh 59.8 / populated 21.0; IMC read lines a page fresh 15.6
  W= 4 shared   p0   : reads fresh 0.95 / populated 3.98 KiB a page -> avoided share 0.763; L2 RFO misses a page fresh 63.2 / populated 31.9; IMC read lines a page fresh 15.1
  W= 4 shared   p4500: reads fresh 0.95 / populated 3.99 KiB a page -> avoided share 0.761; L2 RFO misses a page fresh 61.7 / populated 18.5; IMC read lines a page fresh 15.3
  W= 4 separate p0   : reads fresh 0.94 / populated 3.98 KiB a page -> avoided share 0.764; L2 RFO misses a page fresh 60.8 / populated 33.1; IMC read lines a page fresh 15.0
  W= 4 separate p4500: reads fresh 0.94 / populated 4.01 KiB a page -> avoided share 0.764; L2 RFO misses a page fresh 60.1 / populated 18.2; IMC read lines a page fresh 15.1
  W=10 shared   p0   : reads fresh 1.05 / populated 4.01 KiB a page -> avoided share 0.739; L2 RFO misses a page fresh 64.2 / populated 36.2; IMC read lines a page fresh 16.7
  W=10 shared   p4500: reads fresh 1.06 / populated 4.01 KiB a page -> avoided share 0.735; L2 RFO misses a page fresh 62.6 / populated 22.6; IMC read lines a page fresh 17.0
  W=10 separate p0   : reads fresh 1.06 / populated 4.00 KiB a page -> avoided share 0.735; L2 RFO misses a page fresh 61.1 / populated 36.7; IMC read lines a page fresh 17.0
  W=10 separate p4500: reads fresh 1.08 / populated 4.01 KiB a page -> avoided share 0.731; L2 RFO misses a page fresh 60.4 / populated 21.2; IMC read lines a page fresh 17.2
  in situ (insitu-10): reads 1.803 B/B, writes 2.313 B/B; demand RFO offcore 131.1 a 4 KiB output page (fresh micro W10 70.9): scratch demand RFOs ~13242 a block
  measured analog of f_noRFO at W=10: 0.739 (the inventor's realistic; its ceiling uses 1.0)

== 4. reproduction of the inventor's CD2 rows (inventor inputs, own arithmetic)
  [master WXEHTM] ceiling 17.02 (inventor 17.021), dB/B -1.109 (-1.109); realistic 1.17 (1.175), dB/B -0.588 (-0.588); claim cost real 8.00 (7.997)
  [pr3940 WXEHT] ceiling 15.89 (inventor 15.89), dB/B -0.911 (-0.911); realistic 2.12 (2.115), dB/B -0.481 (-0.481); claim cost real 6.70 (6.704)

== 5. corrected CD2 (own counts, own ThinQ replay; each row adds one correction to the one above)
  C0 ceiling, own counts and replay, inventor inputs                             net  17.01  (stall 18.81 - claim  1.80); reads -1036 KB, wb +38 KB a block; dB/B -1.109  {'W': 7.63, 'X': 4.8, 'E': 2.54, 'H': 0.0, 'T': 2.37, 'M': 1.47}
  C1 + chase excess only on the claimable 47/233 blocks                          net  13.18  (stall 14.98 - claim  1.80); reads -1036 KB, wb +38 KB a block; dB/B -1.109  {'W': 7.63, 'X': 0.97, 'E': 2.54, 'H': 0.0, 'T': 2.37, 'M': 1.47}
  C2 + CPI-type credit base (19.13; wiring 7.03)                                 net  12.58  (stall 14.38 - claim  1.80); reads -1036 KB, wb +38 KB a block; dB/B -1.109  {'W': 7.03, 'X': 0.97, 'E': 2.54, 'H': 0.0, 'T': 2.37, 'M': 1.47}
  C3 + traffic at the measured no-read share 0.738 (CPU unchanged)               net  12.58  (stall 14.38 - claim  1.80); reads -765 KB, wb +38 KB a block; dB/B -0.808  {'W': 7.03, 'X': 0.97, 'E': 2.54, 'H': 0.0, 'T': 2.37, 'M': 1.47}
  C4 + sequential regions priced per removed line, L194 top 13.4 cycles          net  10.79  (stall 12.59 - claim  1.80); reads -765 KB, wb +38 KB a block; dB/B -0.808  {'W': 7.03, 'seq': 5.56}
  C4' as C4 at f_nr 1.0 (the theoretical bound)                                  net  12.76  (stall 14.55 - claim  1.80); reads -1036 KB, wb +38 KB a block; dB/B -1.109  {'W': 7.03, 'seq': 7.52}
  [#3940 head: M absent; pass1 is gone under #3940, so T keeps its claim but loses its credit]
  C2' #3940 WXEHT, CPI base, X corrected, T credit void                          net   9.08  (stall 10.54 - claim  1.46); reads -856 KB, wb +36 KB a block; dB/B -0.911  {'W': 7.03, 'X': 0.97, 'E': 2.54, 'H': 0.0, 'T': 0.0}
  C2'' #3940 WXEH (T not claimed: it waits for the holder)                       net   9.38  (stall 10.54 - claim  1.17); reads -687 KB, wb +9 KB a block; dB/B -0.753  {'W': 7.03, 'X': 0.97, 'E': 2.54, 'H': 0.0}

  realistic
  R0 inventor attribution, CPI base, X on claimable blocks, claim 1.85 ns        net   0.04  (stall  8.04 - claim  8.00); reads -568 KB, wb +38 KB a block; dB/B -0.589  {'W': 6.09, 'X': 0.15, 'E': 0.61, 'H': 0.0, 'T': 0.83, 'M': 0.35}
  R1 sequential regions per removed line, L194 central 6.1 cycles                net  -0.03  (stall  7.97 - claim  8.00); reads -568 KB, wb +38 KB a block; dB/B -0.589  {'W': 6.09, 'seq': 1.88}
  R2 + W at its backend 7.63 with an L3-hit residual 0.28 (10T latency ratio)    net  -0.63  (stall  7.37 - claim  8.00); reads -568 KB, wb +38 KB a block; dB/B -0.589  {'W': 5.5, 'seq': 1.88}
  R3 + cold claim at the measured 1T user-mode zero-fill price 2.88 ns a line    net  -4.66  (stall  7.37 - claim 12.03); reads -568 KB, wb +38 KB a block; dB/B -0.589  {'W': 5.5, 'seq': 1.88}
  R3' as R3 at the fill-buffer bound 12 x 64 B / 24.55 ns = 2.05 ns a line       net  -1.40  (stall  7.37 - claim  8.77); reads -568 KB, wb +38 KB a block; dB/B -0.589  {'W': 5.5, 'seq': 1.88}
  R3 low (L194 2.7 cycles)                                                       net  -5.70  (stall  6.33 - claim 12.03); reads -568 KB, wb +38 KB a block; dB/B -0.589  {'W': 5.5, 'seq': 0.83}
  R3 high (L194 13.4 cycles, inventor's warm claim 1.85 ns)                      net   1.62  (stall  9.62 - claim  8.00); reads -568 KB, wb +38 KB a block; dB/B -0.589  {'W': 5.5, 'seq': 4.12}
  R3 #3940 WXEH                                                                  net  -1.46  (stall  6.54 - claim  8.00); reads -376 KB, wb +9 KB a block; dB/B -0.409  {'W': 5.5, 'seq': 1.04}
  per-region increments over CD1-W, realistic, inventor's warm claim price 1.85 ns, L194 central: X -0.29 ms / -0.023 B/B, E -1.74 ms / -0.159 B/B, H -0.51 ms / -0.063 B/B, M -0.79 ms / -0.099 B/B, T -0.90 ms / -0.073 B/B

== 6. per-line break-even of a sequential claim (volume-free, so x1 and held-out alike)
  #3666          3.0 cycles = 0.612 ns a removed line; break-even claim price at f_miss x f_nr 0.548: 0.336 ns, at 1 x 0.738: 0.452 ns, at 1 x 1: 0.612 ns
  L194 low       2.7 cycles = 0.551 ns a removed line; break-even claim price at f_miss x f_nr 0.548: 0.302 ns, at 1 x 0.738: 0.407 ns, at 1 x 1: 0.551 ns
  L194 central   6.1 cycles = 1.245 ns a removed line; break-even claim price at f_miss x f_nr 0.548: 0.682 ns, at 1 x 0.738: 0.920 ns, at 1 x 1: 1.245 ns
  L194 top      13.4 cycles = 2.735 ns a removed line; break-even claim price at f_miss x f_nr 0.548: 1.499 ns, at 1 x 0.738: 2.021 ns, at 1 x 1: 2.735 ns
  claim prices: floor 0.408, L280 warm 1.422 (x1.3 = 1.849), 1T user zero-fill 2.880 ns a line

== 7. traffic, E2 and reopen condition (b)
  reads removable at f_miss = f_nr = 1: 1036 KB a block, over-claim +38 KB; 0.73 B/B = 657 KB a block net -> needs f_miss x f_nr >= 0.671 (replay x measured analog = 0.548; at f_nr 0.738 needs f_miss >= 0.908)
  inventor ceiling (f = 1 x 1)              : dB/B -1.109 -> 3.012 B/B, E2 floor 74.5 ms (10 GB/s = 83.9)
      CD2 increment on top of #3936 O1-O4 (38-56% of dead fetches): -0.688 to -0.488 B/B
      CD2 increment on top of OM1 (removes 0.27-0.49 of induced): -0.809 to -0.566 B/B
  ceiling at measured f_nr (f = 1 x .738)   : dB/B -0.808 -> 3.313 B/B, E2 floor 82.0 ms (10 GB/s = 83.9)
      CD2 increment on top of #3936 O1-O4 (38-56% of dead fetches): -0.501 to -0.356 B/B
      CD2 increment on top of OM1 (removes 0.27-0.49 of induced): -0.590 to -0.412 B/B
  realistic (f = .742 x .738)               : dB/B -0.589 -> 3.532 B/B, E2 floor 87.4 ms (10 GB/s = 83.9)
      CD2 increment on top of #3936 O1-O4 (38-56% of dead fetches): -0.365 to -0.259 B/B
      CD2 increment on top of OM1 (removes 0.27-0.49 of induced): -0.430 to -0.300 B/B
  fault-coupling credit (ceiling .738, UNKNOWN transfer, not credited): 3.6-8.8 ms x1 (4.47-10.85 ms x1 a B/B)
  fault-coupling credit (realistic, UNKNOWN transfer, not credited): 2.6-6.4 ms x1 (4.47-10.85 ms x1 a B/B)

== 8. implied in-situ price of the inventor's CPU credit (cycles a removed DRAM line)
  ceiling, all regions            : 18.81 ms x1 over 3.771 M lines x1 = 24.4 cycles a line (L194 2.7 / 6.1 / 13.4; #3666 ~3)
  realistic, all regions          : 9.17 ms x1 over 2.065 M lines x1 = 21.8 cycles a line (L194 2.7 / 6.1 / 13.4; #3666 ~3)
  ceiling, sequential E+H+M+T+X   : 11.18 ms x1 over 2.750 M lines x1 = 19.9 cycles a line (L194 2.7 / 6.1 / 13.4; #3666 ~3)
  W alone: 7.63 ms over 1.021 M tail lines = 36.6 cycles a line (random stores; a direct backend attribution, not the L194 mix)
```

Sources: `vocab/prices.md` (corrections, the traffic section, the route-STOP verification);
`synth/INV1/output-memory--1--check.md` s2 and s4 (base 19.13 / 12.10; L194 2.7 / 6.1 / 13.4; #3666 about 3);
`synth/INV1/wiring.md` s1 (7.63 backend); `synth/C/w-feed-w-composition.md` C.3 (65-158 cycles a fault per GB/s);
`synth/C/w-route-stop--verify-accounting.md` s9 and `--verify-mechanisms.md` s5 (reopen (b), the CPU closure with E2
lifted); `map/stops-c.md` L194, L254, L278, L280; `map/stops-b.md` L131, L151, L153;
`research/explorations/contended-first-touch/` (`ft_probe.rs:275-325`, `readback/extras.txt`, `readback/machine.txt`:
i9-10900K, kernel 6.8.0-57).
