# Check: `csp-class-split-page-spelling` (INV1/spelling.md S1), independent adversarial check 1

**Verdict: marginal.** The body is exact. Every count and price I re-ran reproduces. Once the recorded corrections are
charged, though, its realistic saving on x1 falls below the 10.58 ms bar: **about 7.7 ms x1 (band 6.6-10.3)**,
against the inventor's 10.93. Its optimistic ceiling of **15.15 ms x1** still clears the bar, and held-out clears in
every model (12.3-15.0 ms). Under either corrected model, even a pass 1 at its issue floor cannot carry the x1 bar
alone. This is not a likely single-body win. Keep it for composition and do not give it a solo native build. Its
plausibility of saving at least the bar on x1 and held-out is 0.07 (uncertainty 0.5).

Evidence classes are kept apart below. CHECKED means a bounded exhaustive check plus replays on captures and random
programs. MEASURED applies to the shipped kernel only. PRICED means counts times recorded prices. UNKNOWN is marked
where it applies. No wall time exists for this body, and search effort is not mixed with charged CPU.

## 0. Witness

From `/home/user/mibz2`, Python 3 + numpy only, build-free. Inputs:
- captures `$PIC_CAPTURES` = `/home/user/scratch/pic/captures` (MANIFEST.json as in `captures/README`);
- shipped source at `/home/user/scratch/pic/base/src`, pin 10ffe9de12b6;
- PMU bundle `long-visit-pmu-i9/run-20261223T001034Z.tar.gz` at evidence commit
  a6ed34db126687004e7b78317bae502502d92f91, sha256 e96f17ea9d0e1050a435b5e6fc8001ce7e5c57beb6e1dd489873e5efca47291b.
  The script checks this hash against `long-visit-residual/pmu-i9/readback/bundle.sha256` and parses the archive as
  JSON only.

1. `python3 research/explorations/paid-inversion-climb/synth/C/scripts/spell_csp_check_replay.py --json research/explorations/paid-inversion-climb/synth/C/scripts/out/spell_csp_check_replay.json`
   takes 1 min 44 s. Its full output is in `out/spell_csp_check_replay.txt`:
   ```
   captures: 16 blocks, full variant exact: True; naive variant exact on 0
   bounded exhaustive: 926084 cases, 0 failures (full); naive failures 453440
   random adversarial: 20000 programs, 0 failures (full), naive failures 19140, guard failures exercised 19908
   == x1: ckpt 0.2495/code, LONG 0.0577/code, B share 0.381, 64 B steps 0.844/LONG, pieces 3.082/LONG, batches 0.267/page, partial pages 0.160, exact-path bytes 0.00299 of n (2689 B a block), max_adv [895, 589, 664, 341, 737, 129, 555, 1607]
   == dev: ckpt 0.2495/code, LONG 0.0441/code, B share 0.159, 64 B steps 0.343/LONG, pieces 3.024/LONG, batches 0.261/page, partial pages 0.110, exact-path bytes 0.00276 of n (2482 B a block), max_adv [545, 446, 1027, 681, 281, 434, 1066, 551]
   ```
2. `python3 research/explorations/paid-inversion-climb/synth/C/scripts/spell_csp_check_price.py --json research/explorations/paid-inversion-climb/synth/C/scripts/out/spell_csp_check_price.json`
   takes 0.1 s. Its full output is in `out/spell_csp_check_price.txt`. Key lines:
   ```
   x1   long  cycles 47.67M  per unit 27.907  slots 52.47  stall_mem 5.650  misp 0.218  (unit = LONG, n 1,708,051)
   x1   real  cycles 153.95M per unit  5.795  slots 12.38  stall_mem 0.901  misp 0.074  (unit = code, n 26,567,581)
   x1   short cycles 74.00M  per unit  2.977  slots  9.62  stall_mem 0.366  misp 0.004  (unit = code, n 24,859,530)
   == x1: inventor floor 16.05 / realistic 10.93 / pessimistic 3.13 ms x1 (reproduced by importing spell_csp_price.py)
     Model A: bookkeeping at inventor rates 5.40 ms; x1.3 margin -> pre-tax 9.31; after tax low/mid/high 8.79 / 8.42 / 8.05  (no margin: 10.32 / 9.88 / 9.45)
     ceiling (inventor floor case, tax low/mid): 15.15 / 14.50
     Model A break-even pass 1 (mid tax): 1.559 cyc/code with margin, 1.857 without (inventor, no tax: 2.063; floor 1.594)
     Model B [x1]: ... pass 1 1.972-2.096 (central 2.034) cyc/code ...; pass 2 30.04 cyc/LONG (56.8 uops at 3.114/cycle + stall 5.65 + misp 0.248 x 24.8)
       saving pre-tax 9.24 (no margin) / 7.68 (margin); after tax low/mid/high 7.25 / 6.94 / 6.64; break-even pass 1 1.295 cyc/code
       split (no margin, pre-tax): LONG part 5.15 ms (L257 control-flow ceiling 6.3-7.1), short part 4.82 ms, whole-set chase+tables 0.72 ms
   == dev: inventor floor 24.60 / realistic 16.62 / pessimistic 4.38
     Model A: ... after tax low/mid/high 13.42 / 12.85 / 12.28; ceiling 23.23 / 22.24; break-even 2.250 / 2.490
     Model B [c00]: pass 2 25.13 cyc/LONG; after tax 13.87 / 13.28 / 12.69; break-even 2.361
     Model B [c07]: pass 2 24.77 cyc/LONG; after tax 15.61 / 14.95 / 14.28; break-even 2.574
   ```
3. I re-ran the inventor's scripts into scratch files and compared the JSON. `spell_csp_census.py --json`,
   `spell_csp_replay.py --json` (3 min 05 s) and `spell_csp_price.py out/spell_csp_census.json out/spell_csp_replay.json --json`
   are all **identical** to `out/spell_csp_{census,replay,price}.json`. `spell_csp_possible.py` prints the same four
   results (ClassTape->Output True, ClassBits->Output False, AdvOnly->Output False, Tour->ClassTape True; suite 4,476
   blocks, max word length 8).

## 1. Reproduction (step 1): reproduced

- Counts match. On x1: m 26,567,581 (T.N), LONG 1,707,792 and pages 115,382 (block-costs.tsv, `is_open`). On the
  captures: B share 0.381 / 0.159, 64 B steps 0.844 a LONG, pieces 3.08 / 3.02 a LONG, batches 0.267 a page. All
  agree with the inventor's figures to the third digit.
- The shipped side is MEASURED. The raw `real` stream is 153.95 M cycles = 31.54 ms x1, against the inventor's
  decomposition 24.86 M x 2.98 + 1.708 M x 46.8 = 31.55.
- Prices reproduce exactly: x1 16.05 / 10.93 / 3.13 ms (floor / realistic / pessimistic), break-even 2.063 cycles a
  code; held-out 24.60 / 16.62 / 4.38.
- One reproduction gap is in the replay, not the price. The inventor's replay uses the exact per-group guard
  (`p4 + 16 <= limit`), falls back for the rest of the page, and drives pass 2 from a list built in pass 1. The text
  describes something else: the conservative guard `p <= limit - 16 - 4*max_adv`, a rest-of-block fallback, and a
  pass 2 driven by the page's sign mask. Under the described guard, exact-path codes are 0.28% of codes, not 2-3e-5.
  The inventor's pricer already charges the described guard tail (2,348 B a block, 0.029 ms), so the price is
  unaffected.

## 2. Exactness (step 2): no counterexample; CHECKED

`spell_csp_check_replay.py` is written from the text, not from the inventor's replay. It models the following:
- pass 2 finds LONGs from the sign of the physical 256-slot page. The page's tail past `count` holds stale values,
  drawn at random from LONG and inline classes, as the reused scratch page tape does (program.rs:99-128).
- LONG starts are recovered as `cp[j>>2] + sum adv[tape[...]]`, read back from the tape and adv tables.
- the conservative guard is checked at every group start; a failed guard runs pass 2 and then sends the rest of the
  block to the exact path.
- pass 2 runs at every 4-page batch end and before every fold. Folds fire where the shipped emit folds
  (program.rs:140-181), and each fold must find its bytes final.
- a write outside `[0, limit)` is an error.

Results for the `full` variant (mask ANDed with each page's processed prefix):
- **16/16 captures byte-exact**: 8 x1 and 8 held-out, words in tour order, 96 anchored segments.
- **926,084 bounded-exhaustive cases, 0 failures.** Every sequence of 1-3 probe words over 18 lengths
  {0,1,2,15,16,17,31,32,33,48,49,63,64,65,127,128,129,300}, and of 4 words over {0,1,16,17,64,65,300}. Each runs
  with 3 head offsets and 9 tails that put the guard boundary before, inside and after the probe, and under 4
  page/batch/tile configurations, so page, batch, fold and guard boundaries fall at every probe position.
- **20,000 random programs, 0 failures.** They cover zero-length codes (15% of the dictionary), words up to 5,000 B,
  1-6 segments, pages of 4/8/256 codes, batches of 1-4, tiles of 16 B to 32 KiB, and 19,908 guard failures.
- T.possible reproduces. Its 4,476-block suite has words of at most 8 B, so it never exercises the LONG class; LONG
  exactness rests on the replays.
- `research/lean-bwt/LeanBwt/Cost.lean:536` (`spelledLength_eq`) gives the target semantics only. It proves nothing
  about this body.

Four implementation obligations follow. The text implies none of them and the inventor's replay tests none of them.
1. **The mask must be truncated to the processed prefix.** That means at `count` on partial pages (16.0% of pages on
   x1, 11.0% held-out: every segment's last page) and at a failed guard. A mask taken over the whole physical page
   (the `naive` variant) fails on **16/16 captures, 453,440 exhaustive cases and 19,140/20,000 random programs**.
   The failure is a mask bit with no checkpoint, a stale class index, or garbage written over bytes already placed.
   The fix costs about 2 uops a page (bzhi), which is negligible.
2. Pass 2 must finish before the switch to the exact path and before every fold. Both are modelled and checked.
3. The chase stores pi[x >> BITS], so the stop sentinel needs an odd pi entry and the done test must compare against
   it, or done must be detected from the link before the lookup. For bits <= 16 the shipped sentinel is 65,535
   (`stop = (u32::MAX >> bits).min(u16::MAX)`, program.rs:67), so a directly indexed pi would be 128 KiB. Remapping
   the anchor sentinel to code `ncodes` keeps the table at about 4 KB with no per-hop cost. This is an obligation,
   not a counterexample.
4. Classes must be assigned by true edited length, because a word of 16 B or less classed LONG would write before
   its span (`L - 16 < 0`). The shipped dictionary already guarantees this: RLE1's edit tags `elen <= INLINE` inline
   and otherwise LONG (interval_rle.rs:684-694), and zero-length count-only codes are inline. The obligation is
   therefore met.

Other attacks found nothing to break:
- Periodic and multi-cycle blocks, the primary row and the root wrap all fall to the unchanged chase. The body only
  swaps the stored u16.
- The LIMIT cut at 16/17 B and block edges with tight limits are covered by the exhaustive check, as is a block too
  small for the guard (G < 0), which runs wholly exact.
- RLE1 is covered: zero-length codes, edited words (blocks with any word over 65,535 B, or a class over 16,383
  codes, take the shipped path) and edited max_adv. A larger edited max_adv lengthens the guard tail only.

## 3. STOP map (step 3)

- **L226** (PB2-PB4/TB2-TB4, two-pass page-batched branchless dispatch, KILL at 1.29-2.03x; binding CHAIN + MEM).
  This is the same architecture. CSP takes the advance from a GPR u16 table load keyed by the pre-scaled code, so the
  dst chain is a 1-cycle add, and it stores one checkpoint every 4 codes rather than a pair of stores per code. Both
  of L226's binding costs are removed, so this is **not a repeat**. The novelty lies in the representation, not in
  the two-pass split.
- **L257** (visit-kernel ceiling: LONG control flow 6.3-7.1 ms x1; binding SHARE + FT). It **bounds the LONG part**
  of CSP. The LONG-side saving, 5.15 ms (Model B, gross) to about 6.6 (inventor), lies inside that ceiling. The
  rest, 4.8 ms gross, comes from the short-code loop (9.62 -> 6.375 fused uops a code), which L257 does not price.
  CSP does not repeat L257, but it cannot exceed it on the LONG side.
- **L245** (uniform-64 one-pass dispatch, KILL; binding XFER (FT): warm equal, one-thread-fresh gains not carried to
  four threads). This is the nearest prior with no per-code test. CSP keeps one 16 B store a code, whereas L245 used
  two YMM stores and was store-commit bound. L245's transfer lesson still applies, because every CSP price is
  one-thread count-warm (UNKNOWN tau, §4.6).
- L212 doubled the LONG exits under unrolling; CSP's pass 1 has no exit. L211's tzcnt/blsr chain applies only to the
  pass-2 walk (1-cycle blsr chain, off the fill). Lessons 1-2 (dependent chains) are respected.

## 4. Missed charges and the corrected price (step 4)

All figures are ms x1 on x1 at 4.881 GHz. The shipped stages replaced are the in-loop part of spell+check in
`Program::emit` (spell_program_page / spell_codes_fast / copy_long_avx2_bl64), 31.54 ms MEASURED. Additions: one load
a hop in `run_out_u16_const_bits`, and tables at `Program::capture`. First touch, CRC, RLE1 and Track T are unchanged.

1. **First-touch coupling tax, not applied by the inventor.** vocab/prices.md (whole-call reconciliation) charges
   5.6-13.6% on any saving that leaves DRAM traffic unchanged. CSP is traffic-neutral: same output bytes, and its
   added checkpoint stores, tape re-reads and pass-2 stores are L1-resident. Applying the tax alone moves the
   inventor's own 10.93 to **10.32 / 9.88 / 9.45**, already below the bar at mid tax.
2. **Bookkeeping margin (calibration rule 8, x1.3).** The inventor's `bookkeeping_ms` 0.75 counts only the chase,
   the tables and the guard tail. The state that keeps the split exact costs **5.40 ms** at the inventor's own rates:
   checkpoints and guards 0.86, page mask 0.42, mask walk 0.80, position recovery 2.45, batch exits 0.16, chase pi
   0.54, tables 0.18. The 1.3x margin on that adds 1.62. **Model A** (the inventor's items, the margin and the tax)
   gives **8.79 / 8.42 / 8.05**.
3. **Pass-2 memory stall (Model B, a measured analog).** The inventor charges a 1.2-cycle byte residual a LONG. The
   shipped LONG-only stream (`long`, true lengths, no short codes, so no entry mispredicts) carries **5.65 stall
   cycles a LONG** (0.50 L1 misses a LONG on the long buffer, which holds about 117 KB a block of distinct LONG bytes on the x1 captures and is therefore L2-resident; rs_sb 1.95). CSP's pass 2 performs the
   same source loads with the same per-LONG mispredict structure: 0.25 against the stream's 0.218. In non-stall,
   non-mispredict cycles the stream runs at 3.114 slots a cycle, which matches the inventor's rfill 3.0-3.5. The
   whole gap is therefore the stall.
   - Pass 2 = 5.65 + 56.8 / 3.114 + 0.248 x 24.8 = **30.04 cycles a LONG**, against 25.71.
   - The real stream's 23.95 M stall cycles split as short 9.10 + LONG 9.65 + interaction 5.2. Only the interaction
     disappears when the entry mispredicts go; the inventor's model implicitly removes about 12 M.
   - Model B, with pass 1 at the short stream's achieved rate (1.972 if stall scales with the work, 2.096 if it
     stays constant; central 2.034), the margin and the tax, gives **7.25 / 6.94 / 6.64** (8.72 / 8.35 / 7.98 with
     no margin).
4. **Pass-1 rate (UNKNOWN; decides the short half).** My resource bounds:
   - issue 6.375 / 4 = 1.594 (floor);
   - 3 loads a code on p2/p3 >= 1.5, about 1.7 if a third of the 1.25 STAs a code land on p2/p3;
   - store commit 1.25 + 0.234 split stores (16 B at random offsets) = 1.48;
   - dst chain 1.0.

   The shipped short loop reaches 3.685 slots a cycle in non-stall cycles, giving 1.73 + stall 0.24-0.37 =
   **1.97-2.10**. This agrees with the inventor's 1.998. A static llvm-mca model, used as a screening aid only and
   not as evidence (stops-c lesson 7), points the same way: shipped 2.0 cycles against 2.98 measured, CSP 1.50
   static, giving about 2.2 by the same ratio.

   **Break-even pass 1 for the x1 bar** (mid tax):

   | model | with margin | without margin |
   |---|---:|---:|
   | inventor's items (Model A) | 1.559 | 1.857 |
   | measured analog (Model B) | 1.295 | 1.581 |

   The issue floor is 1.594. Only Model A without the margin leaves room above the floor (up to 1.857), and its
   realistic 1.998 still misses the bar; in the other three cells the bar is out of reach even at the floor.
5. **Remaining charges, each small:**
   - guard tail: per-block max_adv 129-1,607 B gives 2.5-2.7 KB a block on average (0.5-6.4 KB) on the shipped path. Most of it falls inside
     the shipped 4 KB exact tail, so the inventor's 0.029 is conservative. RLE1-edited words add at most 255 B per
     run, so the tail grows by under 0.1 ms;
   - chase pi load 0.10 cycles a hop (UNKNOWN). The 12-lane kernel is latency-bound at about 4.8 cycles a hop, but a
     13th live GPR can spill (lesson 9); band 0-0.25 cycles, 0-1.36 ms;
   - tables 0.18;
   - fallback: none on Wikidata (classes of about 1,000 codes a block, against 16,383);
   - CRC: folds stay tile-for-tile and hot;
   - batch exits forced by folds: 0.267 against 0.25 a page;
   - L1: +8-10 KB of tables (the captures hold about 2,000 dictionary codes a block, about half of them LONG) beside the same 29-32 KB slot table (UNKNOWN, pessimistic 0.54); tables at 2,000 rather than 1,839 codes a block add about 0.02 ms.

   None changes the conclusion.
6. **Transfer to ten workers fresh (UNKNOWN tau).** All prices are one-thread count-warm. The positive evidence is
   that a control-flow change transferred at 0.98 one-thread fresh (journal 2026-12-22) and that fresh LONG-visit
   cost is additive (+43%, P11). Against that, L245 did not transfer to four threads, and in situ the stage runs at
   IPC 1.06. Every central figure above uses tau 1; tau 0.8 would take Model A to 6.7.
7. **Held-out regime.** At the same n, with the inventor's dev regime and the c00/c07 PMU streams:
   - the shipped LONG-only stream is cheap there (20.6-20.8 cycles a LONG);
   - CSP's pass 2 prices at 24.8-25.1;
   - corrected savings are Model A **12.85** (mid tax, margin) and Model B **13.28 / 14.95**;
   - break-even pass 1 is 2.25-2.57.

   Held-out clears in every model, so **x1 is the binding regime**.

**Own numbers:**
- **ceiling 15.15 ms x1.** This is the inventor's floor case at the low tax. With the measured 5.65-cycle stall
  taken as the pass-2 floor, it is 13.5.
- **realistic about 7.7 ms x1.** This is the midpoint of Model A 8.42 and Model B 6.94, both at mid tax with the
  margin. The band runs from 6.6 (Model B, high tax) to 10.3 (inventor's items, low tax, no margin).
- **held-out realistic 12.9-15.0.**

## 5. Novelty and duplicates (step 5)

The novelty is **a new representation**, and the candidate is **not a recombination**. ClassTape is a signed,
class-ordered code pre-scaled by 2, so one GPR serves both the u16 adv index (scale 1) and the 16 B slot index
(scale 8), and the class lives in the sign bit. Ckpt (one u64 every 4 codes) makes a test-free true advance leave an
exact, recoverable hole. Neither exists among the 34 catalogued operations. The page architecture is L226's two-pass
split, but the new artefacts are what remove L226's binding cost. The fact that makes it cheaper is that the per-code
class test, its shift and the widths decode leave the 93.6% short path (9.62 -> 6.375 fused uops a code), and the
0.83 entry mispredicts leave the LONG path.

**duplicate_of: none.** c6 (an MTF recency head) and c9/c10 (pre-paired literals) work on other artefacts; c1-c5 and
c7-c16 are STOPs of other cells.

## 6. Plausibility, uncertainty, verdict (step 6)

To clear the x1 bar, three things must hold at once:
- pass 1 at 1.86 cycles a code or less at the mid tax (1.95 at the low tax), within 17-22% of its issue floor;
- pass 2's source stall near the inventor's 1.2 cycles a LONG, against 5.65 measured on the shipped analog;
- the bookkeeping exactly as priced (no x1.3).

Held-out clears on its own. **Plausibility 0.07; uncertainty 0.5**, wide because tau and both pass rates are UNKNOWN,
though nearly all of the band lies below the bar. The checked estimate is not near the bar from above, and **this is
not yet a likely wall win**. Verdict **marginal**: the ceiling is above the bar and the realistic is below. Keep it
for composition (it is additive with front and construction bodies; composition factor c is about 0.88 robust) and
build nothing for it alone.

## 7. Next action and refine hint

- **Cheapest step that would raise it (build-free):** price a pass-2 source-prefetch walk. It would run over the
  batch's sign mask before the fill (tzcnt/blsr, src load, prefetcht0: about 4 uops, about 1.3 cycles a LONG) and
  would be set against the 5.65-cycle stall the shipped LONG-only stream measures. CSP reaches the bar only if pass 2
  reaches about 26 cycles a LONG or less while pass 1 stays at 1.86 or less. If the prefetch cannot remove at least
  3 cycles a LONG on paper, retire CSP to composition.
- **Cheapest step that would kill it (native, only if the build-free step passes):** add two `lv_pmu` streams,
  `csp1` (pass 1 over all codes) and `csp2` (pass 2 over the LONG masks), to the existing long-visit PMU harness.
  Run them one-thread count-warm on x1. Kill if pass 1 exceeds 1.86 cycles a code or pass 2 exceeds 27 cycles a LONG.
- Scripts: `synth/C/scripts/spell_csp_check_replay.py`, `synth/C/scripts/spell_csp_check_price.py`; outputs in
  `synth/C/scripts/out/spell_csp_check_{replay,price}.{json,txt}`.
