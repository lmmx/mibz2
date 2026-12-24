# Check: R3 post-p8-residual (row-order prefix reuse, "one-band path cache")

Status: FINAL (2026-12-24 ~18:05Z). Independent adversarial check, build-free (Python 3 + numpy; T is used only to
check decoded output). Scripts and raw outputs: `research/inversion-discovery/rounds/R3/checks/post-p8-residual/`.

**Verdict: EXACTNESS CONFIRMED and COUNTS CONFIRMED, but PROMISING is NOT SUSTAINED.** The corrected verdict is a
STOP for scalar realisations (VM-rejected) and CONDITIONAL break-even for the SIMD form, at most about one bar. The
candidate measured its saving against a P8 body that was already VM-stopped, and priced it at the 1.33-1.433 ns
MLP-hop allowance that P9 and P9.3 showed is not realised. Two costs did not shrink in its arithmetic as they
would in practice. Per-band work does not shrink with own steps, and the static lane design is 5-8x imbalanced.
Once both are fixed, the candidate's own reject rule (B > 174 us/block) rejects the scalar kernel at 175-233
us/block. The principal's native P10 (written after the candidate's file; I read it only after my screen) measured
256-354 us/block, i.e. 1.32-1.40x Open's replaced stages all-in.

## 1. Exactness: confirmed (no counterexample)
Implementation: `p8ref.py`, a runs-only replay written from the definitions, not from the candidate's scripts.
It uses the L runs and p only: the F-piece table (thick run segments split at p, plus maximal same-byte LF(R)
blocks), Q_a successors and R-components. It covers P8, the candidate's prefix reuse, a terminal-reuse variant
(as in the native `simulate_pr`) and lane segmentation. The decoder never needs w': r = min(j*-1, w_B-1) suffices,
because P'_i, i <= r, stays in P_i's thick run and is not p, so w'-1 >= r automatically.
- **Exhaustive** (`test_exhaustive.py`): every L in {0,1}^1..12 and {0,1,2}^1..8, EVERY primary row, LIMIT 1 and 2.
  That is 327,852 cases: 292,378 with a multi-cycle psi (periodic and non-BWT columns) and 153,800 with p inside a
  thick run. In every case, plain P8 == reuse == reuse+terminal == segmented lanes == oracle co-travel bands from
  psi. The Open-shaped chase over the band data (words + Q_a[I+k]) == `blocks.plain_inverse(L, p)`. **0 failures.**
  Raw output: `ex_bin_1_6.jsonl`, `ex_bin_7_12.jsonl`, `ex_ter_1_8.jsonl`.
- **Random real BWTs** (`test_random.py`, bzip2 rotation sort with index tie-break): lz / runs / periodic u^k /
  Fibonacci texts, n <= 2000, LIMIT 1-16, every p for n <= 120. That is 123,730 cases (42,070 periodic, 79,522 with p
  in a thick run), with 0 failures (`rand_s7.jsonl`).
- **Captured blocks, all fresh for this candidate**: fit 1, 52, 97; held-out 229, 233, 287, 301, 319; plus 415
  (held-out, p inside a 7,515-row thick run). m, bands and long bands equal block-costs.tsv. The chase over the
  reuse band data equals the captured T on all 9 blocks (`recount_[abc].jsonl`).
- The proof text's claim "past B's end P'_{w_B} falls in B's thin end run" is false when P_{w_B} = p inside a thick
  run. It only motivates the cap, which is conservative, so nothing changes. RLE1 seams and CRC are untouched (band
  data is bit-identical). The R1 periodicity contract is inherited unchanged.
- Side observation, not against the candidate: band partitions are not unique. A coarser rule (equal word +
  Q-consecutive successor, no co-travel) merges 16 of 124,562 small cases that co-travel bands keep apart
  (`coarse_vs_cotravel.json`; e.g. L=110100100, p=0, LIMIT 1, rows 2 and 3). Both rules decode correctly. P8/reuse
  produce co-travel bands, which equal Open's on the 233 real blocks (native P9/P10).

## 2. Decisive counts: independently recomputed (9 fresh blocks, runs-only)
| quantity | this check (9 blocks) | candidate (24 blocks) | principal native x1 (P10) |
|---|---:|---:|---:|
| own strip steps / P8 steps | **0.3768** (per block 0.304-0.431) | 0.3663 | 0.3723 |
| own lookups / P8 lookups (no terminal reuse / with) | 0.4183 / **0.4140** | - | 0.4110 |
| bands reusing >= 1 step / fully (all strip steps) / incl. terminal | 30.2% / 12.1% / 6.35% | 30.9% / 13.1% / - | - / - / 6.4% |
| reused steps between row-adjacent bands | 81.4% | 82% | - |
| x1 own steps / reused | 4.24M / 7.01M | 4.12M / 7.13M | 4.19M / 7.11M |
The counts are right to within 3%. The candidate's "<= 5M lookups" claim quotes steps (4.12M) without the 0.83M
terminal lookups. All-in lookups are 4.96M x1, right at the edge of P9's "< ~5M" window, not clearly inside it.

## 3. Charges the candidate missed or under-stated
1. **Per-band work does not shrink.** The VM screen multiplied P8's ALL-IN 8-lane price (7.1-7.9 ns per step,
   which includes per-band costs) by own steps, so per-band work was scaled down by 0.37x as well. Per band there
   remain a terminal lookup, the band record, the tape copy, the band-end exit and the refill. Holding that per-band
   cost b fixed at 8.5-20 ns (s = (B - bands x b)/steps from P9's 342-383 us/block), adding cache writes (0.4-0.8 ns
   per own step) and the reuse decision on the 42.7% of bands with a non-empty cache: B_reuse = **175-233 us/block**.
   That is above the candidate's own reject line of 174 for every split (`budget.out`; the candidate's own
   arithmetic gives 165-187). Native P10: pr 332-354, prbal 284-314, prb 256-258 us/block. Callgrind there finds
   1-2 mispredicts per band and about 25-40 ns of work per band.
2. **Cache writes per own step** (row, piece, prefix-min margin, byte: 13 B, as in the native frame) were
   uncharged: 0.96-1.03 ms pf at the chunk32 proxy. In SIMD form AVX2 can only write per-lane caches by scatter.
3. **Mispredicts**: 1 per band was charged; P10 measured 1-2 (fresh/reuse decision, terminal exit, band-start piece).
   Adds up to +3.02 ms pf.
4. **Lanes.** "Lanes = contiguous row segments (8-16 per block)" is badly imbalanced. Lane work (strip steps)
   concentrates: one R-component holds 13-41% of a block's steps, and a 1/16 row segment holds 5-8x the mean.
   Static S=16 runs at efficiency 0.13-0.20 (K=16) or 0.26-0.39 (K=8), i.e. close to one lane, so the 8-lane MLP
   allowance does not apply. Dynamic ~256 segments reach 0.77-0.94 at K=8, but lose 2.1-6.7% of the reuse and need
   about 255 boundary fix-ups per block. S=1024 loses 8-18% (`lanes4.jsonl`). P10: "interleaving makes it slower".
5. **Step price.** 1.33-1.433 ns is P8's CONDITIONAL MLP-hop allowance. P9 measured scalar realisations at 10-16x
   that hop and P9.3 measured exact AVX2 at ~2.85 ns/lookup (VM). A branchless window also needs balanced pieces
   (P10 estimate 15-35 us/block = 3.5-8.2 ms), which was not charged.
6. **Baseline.** "Saves 5.6-6.3 ms" is measured against P8, whose body is VM-STOPPED. "27.3-27.7 ms vs Open"
   uses the disowned allowance.

## 4. Corrected budget (x1 ms pf, map/prices.md rows; CONDITIONAL allowances as in P8; `budget.py`)
| item | count | price (row) | ms |
|---|---:|---|---:|
| own strip lookups, S=256 lanes | 4.34-4.66M | 1.33 rand_hop_mlp_open_l2 10T i9p:4961 .. 1.4331 chase pf (CONDITIONAL) | 5.77-6.68 |
| band finish (terminal lookup + record), minus 53,228 terminal-reused | 774,630 | 5.92 elim_seal floor 10T (i9f) | 4.59 |
| reused entries (byte copy .. 7 B) | 7.11M | 0.017 word_copy_chunk32_byte 10T i9p:4989 (proxy) | 0.12-0.85 |
| cache writes per own step (13 B) | 4.34-4.66M | 0.017/B chunk32 proxy (CONDITIONAL) | 0.96-1.03 |
| per-band exits, 1-2 mispredicts | 827,858 | 3.65 branch_miss 10T i9p:5146 | 3.02-6.04 |
| lane fix-ups (255 cuts/block) | 59.4K | 3.65 + ~5 ns (estimate) | 0.51 |
| F-piece table | 755,021 | 7.79 strip floor 10T (i9f) | 5.88 |
| **corrected body** | | | **20.85-25.58 (central 23.2)** |
| + balanced pieces for a branchless window (P10 estimate, VM-derived) | | | 24.3-33.7 |
- Against P8 at the same allowance (25.74-26.90) the saving is **0.15-6.05 ms, below the 8.05 ms bar**. Against
  Strips->Bands (replaced 47.84, bar budget 39.79) it is 22.3-27.0 ms **only at the allowance**. VM evidence
  rejects that allowance for scalar code: P10 measured all-in 311-331 vs Open ~236 us/block, i.e. 1.32-1.40 x 47.84,
  about 63-67 ms pf-equivalent (a reject-only heuristic), above the budget. The SIMD form is estimated at about
  50-66 ms VM against Open 48-70 ms (P10: 50-55 vs ~55): break-even.
- Strips->Bands has no 10 GB/s cap. Even a free construction leaves the gap, as the candidate itself says.

## 5. Chain precomposition on top (the "1.29-1.93M lookups" variant)
`chain_check.py` (blocks 1, 287, 415) reconciles the three chain numbers:
- The candidate's model (V1, fine fragment = L-run ∩ F-piece, "absorb" counting) reproduces at 0.281-0.292.
- A record-implementable version (V2: (strip, target) entries; the first record step is not absorbed) gives
  0.294-0.309.
- The principal's native 0.696 is a different count, coarse single-target and one per chain (V3 here: 0.674-0.712).
- With reuse, V2 gives 0.106-0.122, which confirms the candidate's 0.114.

The table has 1.15-1.24 entries per strip, about 0.91M x1, and the candidate did not price it. Chains save 2.89M
lookups = 3.85-4.15 ms at the allowance. The table costs 2.7-7.1 ms (3 ns to 7.79 ns strip floor per entry). Net
-3.2 to +1.5 ms: the combination does not rescue the mechanism.

## 6. Ledger and literal section (candidate s1-s2)
The arithmetic reproduces: P8 saves 20.95-22.10 ms at its allowance, and the 10 GB/s gap after P8 is 47.6-48.8.
The class split is an allocation, not a measurement. "About 119 ms with every kernel at its floor" is loose;
pf/10T floors give about 105-119 depending on how D1 overlaps spell_settle. The literal STOPs are consistent with
the cited stops; I spot-checked the literal wiring ceiling 4.80 + 1.73 = 6.53 ms.

## 7. Strongest objection
Prefix reuse removes 59% of P8's dependent lookups exactly, but not the per-band work. Each of the 827,858 bands
still needs a terminal exit, a fresh/reuse decision, a band-start piece and a record plus tape copy (1-2
mispredicts and about 25-40 ns per band on the VM). The candidate's screen scaled that work down with the own
steps. Held fixed, the scalar kernel exceeds the candidate's own 174 us/block line (175-233 build-free, 256-354
native). The family floor is Open's own per-band cost: to beat Open decisively a construction must emit fewer bands
or batch band records branch-free (P10), not merely make fewer lookups.

## Scope of the STOP
The STOP applies to per-band-start forward simulation with row-order prefix reuse over the LIMIT-16 R, any scalar
kernel, with Open wiring. It does not cover an AVX2 per-lane-cache kernel, which is a break-even CONDITIONAL at
about one bar at most, parked as in P9.3/P10. Re-open only with a premise that removes or batches per-band work.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R3/checks/post-p8-residual
python3 test_exhaustive.py 2 1 6; python3 test_exhaustive.py 2 7 12; python3 test_exhaustive.py 3 1 8   # ~100 s
python3 test_random.py 7 95                     # 95 s budget, seed 7
python3 recount.py 1 233; python3 recount.py 52 97 287 319; python3 recount.py 415 229 301
python3 lanes_check.py 1 52 287 415; python3 chain_check.py 1 287 415; python3 coarse_vs_cotravel.py
python3 budget.py                               # corrected budget + VM screen -> budget.out
```
