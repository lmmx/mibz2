# R4 check: word-dag (independent adversarial check)

Status: RUNNING (2026-12-24). Checker: R4 adversarial check of rounds/R4/word-dag.md. Build-free.
Scripts/raw outputs: rounds/R4/checks/word-dag/.

## Question
Does word-dag's claim hold?
- (A) Content suffix DAG from the strip IET: STOP (cost-bound) at 45.97 / 55.15 / >=62.34 / 62.09 vs 39.79.
- (B) Forward same-past tower FT: exact (FT bands == R2 bands == Open's), 2.37M dependent walk events x1
  (0.887x Open steps), 0.440 scalar exits/band, charged 27.82 ms pf under C1+A2-A6; CONDITIONAL ~1 bar.

## Plan
1. Read wdag.py / agg.py / price.py / stab.py; locate every oracle use (sa, lcp, T, isa, lf) -- DONE (see s1).
2. Re-implement FT independently from runs + p + n (LF bases from run counts, no lf/psi oracle); compare with
   my own backward tower, a brute-force first-return signature partition, and Open's sealed bands (dsl.py
   arena + elimination replay, imported read-only from the R2 checker) on exhaustive small (L, p, LIMIT).
3. Adversarial cases: p in a thick run / at run ends, bucket boundaries, periodic (g > 1) and multi-cycle
   malformed L (closure semantics), fn-chain precompute termination, RLE1/CRC end-to-end on captures.
4. Recount on fresh blocks (not used by the inventor; incl. held-out): walk searches, jumps, lane exits,
   splits, lane starts, literal bands, fn strips, spans, depth, subtree (drain) sizes, working set.
5. Recharge against Strips->Bands 39.79 pf with P9/P9.3/P10 realisation evidence; list uncharged items.

## Progress
### s1 Reading of the inventor's scripts (done)
- wdag.py builds FT from `b.lf()` (oracle LF, equal to the run-derived LF bases) and `b.open_retained()`;
  sa/T/lcp/tour used only for checks and SA-interval counting. No oracle feeds a charged count.
- fn-chain precompute loop (wdag.py:381-387) has NO cycle guard: hangs on any fn-strip cycle (malformed,
  multi-cycle L). To be demonstrated in s2.

### s2 Exhaustive exactness (`exh_ft.py`; own setup/FT/BT from runs + p; outputs exh_*.json) -- DONE
| alphabet, n, LIMIT | cases | single-cycle | g > 1 | multi-cycle | fn-chain cycle | FT==BT==brute==Open | decode==walk | c does not divide n | secs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| ab, <=12, 0-4 | 450,570 | 40,160 | 7,920 | 410,410 | 144,894 | all | all | 250,560 | 30.1 |
| abc, <=8, 0-3 | 295,248 | 38,820 | 3,732 | 256,428 | 86,285 | all | all | 149,040 | 17.0 |
| abcd, <=6, 0-2 | 92,844 | 16,068 | 1,680 | 76,776 | 31,336 | all | all | 32,832 | 5.0 |
| total | 838,662 | 95,048 | 13,332 | 743,614 | 262,515 (0 single-cycle) | 838,662 | 838,662 | 432,432 | |
- Open = R2 checker's `open_sealed_breaks` (dsl.py arena + elimination replay + seal), imported read-only;
  D-break sets and band counts equal on every case, incl. p inside thick runs (402,539 cases) and malformed L.
- **Defect (inherited from R2, forward mirror):** the fn-chain precompute has fn-strip cycles on 262,515 cases
  (exactly R2's nested-chain cycle count); wdag.py:381-387 would never terminate there. Unreachable from R, so a
  visited-mark guard fixes it at ~0 ms. The memo-hop price assumes this guard; a 32-hop capped iteration instead
  would cost up to the chain length in hops.
- **Spec wording defect:** "n % length == 0, repeat the primitive word" is not the R1 contract: 432,432 cases
  have closure c not dividing n; output must be W^inf cut at n (or route to the plain walk). Not a band defect:
  FT bands equal Open's on every case, so Open's unchanged chase gives Open's behaviour.

### s3 Block 47 regression (`recount_ft.py 47`; LF bases from run counts) -- DONE
22/22 fields equal to the inventor's check47.jsonl (pieces 9,331, walk searches 3,503, jumps 2,234, lane exits 337,
splits 138, lane starts 342, literal 856, fn 1,106, chain sum 2,890, max level 905, ...). Words == T (first and
last row of every band), full decode == T, RLE1 + CRC-32/BZIP2 == stored CRC.
New: the largest step-0 subtree holds 32.5% of block 47's walk searches -> 16-lane greedy efficiency 0.19 (drain).

### s4 Fresh-block recount + end-to-end (`recount_ft.py`, `agg_check.py` -> agg_check.txt) -- DONE
Blocks (none used by the inventor): fit 1, 65, 114, 176, 26, 77, 143, 200; held-out 218, 333, 377, 429, 252, 289,
365, 397; plus p strictly inside a thick run: 63, 101, 216 (fit), 231, 415 (held-out) and 54 (deepest, inventor's).
- **Exactness: holds on all 22.** Bands == Open per class (literal/short/long counts from block-costs.tsv), words
  == T at first and last row of every band, full decode (bands + Q order, tour from the mark) == T, RLE1 decode +
  CRC-32/BZIP2 == stored CRC, floor widths == n - m, lane starts == lane exits + all-root splits.
- **Counts (checker 16 fresh):** walk searches 184,847 = 0.940 x Open steps (inventor 16: 0.887); per block
  0.696-1.153 (> 1 on 6 of 16). x1: 2.38-2.61M by anchor; pooled 32 blocks 2,443,378 (steps anchor) vs inventor
  2,367,494 (+3.2%). Jumps 1.48M (+3.8%), span>16 0.55M (+9.5%), scalar exits 363,945 = **0.440/band (confirmed)**,
  lane starts 254K, literal 0.577 of bands (x1 exact 0.554). Max span 200 (no 3rd 16-ary level), max level 7,172
  (377; 8,692 on 54): lane-stack spill path needed on deep blocks.
- **Uncharged: lane drain.** DFS per step-0 subtree: the largest subtree holds 5.6-21.7% of a block's searches
  (median 12.4%; 32.5% on 47). Occupancy-weighted cost of the greedy 16-lane schedule (iteration = min(16 x 2.85,
  active x scalar)) = **1.18x** the ideal event cost (search-weighted; 1.02-1.41), 1.28x with a 7.9 ns scalar tail,
  1.08x with 8 lanes; 47 1.59x, 54 1.47x. Critical path (walk searches on the deepest chain) exceeds total/16 on
  2 of 16 blocks; work stealing would copy ~7.5-12.6 KB of prefixes per block (cheap) but cannot beat the path.
- **Working set** (16 B/F-segment, 8 B/cut entry, chain bytes, 8 B/component, 16 x 1 KiB stacks): 159-262 KiB,
  377 above 256 KiB before any output buffers (R2-check A1 risk, inherited).
