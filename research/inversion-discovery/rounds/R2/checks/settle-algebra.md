# Check R2 settle-algebra (independent adversarial; build-free)

Status: **FINAL** 2026-12-24. Checker scripts and raw outputs: `rounds/R2/checks/settle-algebra/` (replay at the end).
Verdict: **exactness CONFIRMED** (scope LAM >= 15); **charging INCOMPLETE**. Two uncharged items, each priced with
the candidate's own price rows, consume the 0.89 ms atlas-basis margin. The corrected verdict is **STOP** on par_fused
at every prices.md settle basis, STOP on direct, and STOP for the copy variant (unchanged).

## Question
Refute or confirm R2 "settle-algebra": a word-level CRC/RLE1 settle on Open's tour (Construction W) and a copy
variant (C). Two parts: (1) exactness; (2) charging. Recount the decisive counts on >= 3 blocks, then recompute the
cost and the saving against the right budget.

## 1. Exactness: CONFIRMED (no counterexample inside the candidate's scope)
The harness is independent and shares no code with the candidate (`exact.py`). It has:
- its own table CRC-32/BZIP2 and GF(2)[x]/P arithmetic, including x^-1;
- an RLE1 reference transcribed from `src/rle.rs::unrle_scalar`: count byte 0..255, and RunUnfinished on a missing
  count byte;
- Construction W implemented decoder-side only, as specified:
  - per-entry precompute (inert flag, C_raw, suffix state);
  - a black-box RLE1 scan (first <= 4 bytes, jump to the suffix state, demotion on a count byte);
  - tiles cut at visit boundaries, and sub-tiles cut at every count byte;
  - kept terms C_raw(W)·Bn[e&255]·An[e>>8];
  - 16-B chunks aligned on the write address, kept bytes masked to 0, hi/lo halves × x^(32-8e);
  - unreduced accumulation with the bit length asserted (<= 128), one reduction per sub-tile, and Horner over
    sub-tiles, run extensions and tiles;
  - the skip map built from the specified flips plus the kept|kept seam fix, asserted equal to "chunk fully covered
    by kept bytes".

| suite | cases | what it covers | result |
|---|---:|---|---|
| A, every origPtr | 190,971 | 400 random small cyclic texts (n 6-33) put through the BWT; every p; Open tours at LIMIT 1/2/4 (21,219 single-cycle tours, each × LAM 3/4/8 × tiles of 1/5/12 B); 1,968 short-cycle (periodic) walks routed to the fallback; 30,618 RunUnfinished cases | all match |
| B, periodic | 8,262 | T = u^k replicated at the T level with entries shared across copies (Q1 contract), including the Q1 seam case (aaxaa)^3 | all match |
| C, adversarial | 20,000 | random dictionaries (words of 1-33 B) over {a,b}, {a,0x00}, {a,0xff}, {a,0x01,b}, so count bytes 0/1/255/97/98 occur; LAM 3/4/5/8/16; tiles of 1 B to 8 KiB; 8,184 count-byte demotions | all match |
| D, LAM-16 geometry | 8,000 | long words of 17-69 B (15% made non-inert) mixed with short quartet-completing words; seams at every alignment; count bytes forced into kept words' first 4 bytes (28,175 demotions); tiles 1 B to 8 KiB; flip skip map asserted | all match |
| E, captured blocks | 6 | blocks 47, 120, 41, 387, 359 and 5 in chunk mode at LAM 16 with 8 KiB tiles (41 has 73 frames) | stored CRC and reference frames reproduced on 6/6; the decoder-side kept counts equal `counts.py` on 6/6 (`exact_blocks.txt`) |

The CRC, the frames, RunUnfinished and the post-RLE1 length are identical in every case.

**Scope boundary.** This is outside the candidate's LAM 16-64 range; record it as a guard. The flip plus seam-fix skip
map needs kept words of at least 16 B (LAM >= 15). With shorter kept words, a 16-B chunk can hold bytes of three or
more kept words, or a seam chunk need not be full. The skip set then contains non-kept bytes and the CRC is wrong,
so a valid block would fail BlockCrc. Counterexample (`scope_counterexample.txt`): the words
`aa\1\1 | a\1\1\1 | aa | a | \1 | \1\1\1 | a\1\1\1 | a | a` at LAM 3 in one tile give 0x2122dd52 against the true
0x332fbf35. The suffix-state jump separately needs |W| >= 4.

Other exactness checks:
- **Primary row, malformed input, periodic blocks.** Confirmed: a tour from p, the shipped short-cycle route to
  RetryFromRuns (suite A), and identical RunUnfinished and BlockCrc.
- **Assurance caveat.** Confirmed and extended. The CRC no longer re-reads the bytes of kept visits, so a long-word
  copy defect would escape it. In the 3,528 tiles with a frame, the in-place expansion (`copy_within`) moves kept
  bytes that the CRC also no longer reads, so a shift defect would escape too. This needs B5/independent scrutiny
  if the mechanism is built.

## 2. Counts recomputed independently (`counts.py`, `counts12.jsonl`)
On the 12 map blocks (47, 120, 194, 85, 5, 41, 359, 367, 305, 321, 399, 387), the following equal the candidate's
`all233.jsonl` per block **exactly**:
- kept visits and kept bytes;
- 16-B skippable, partial and total chunks;
- gaps and gap bytes;
- kept|kept seams, tiles, tiles with a frame, and frames;
- content-distinct kept words and their bytes.

My own table CRC of my own unrle output equals the stored CRC on 12/12. On these blocks the decoder's demotion rule
(count byte inside the word) and count.py's rule (frame span touching the word) give the same kept set. The union of
skippable chunks counts chunks that straddle a tile boundary; per-tile skipping finds 198 fewer on 6 blocks (0.085%,
about 0.01 ms, negligible).

**Count error: the precompute.** `count.py` deduplicates kept words by *content* (`words.setdefault(Tb[a:a+l])`). A
decoder has one LONG dictionary entry per band, and it cannot deduplicate without hashing (hash_intern_word, 75 ns at
10T, i9p:5104).

| LONG entries | 12 blocks: entries / bytes | 233 blocks: entries / bytes |
|---|---:|---:|
| Open's dictionary (bands with words > 16 B) | 5,473 / 511,957 | 106,866 / 10,244,526 |
| candidate (content-distinct kept words) | 3,259 / 337,760 | 64,073 / 6,788,630 |
| ratio | ×1.68 / ×1.52 | ×1.668 / ×1.509 |

Sources and cross-checks:
- The 12-block counts use the census-tour band definition and equal P8's Open-verified long-band counts on blocks
  47/120/194/305/359/367 (130/514/376/399/468/528).
- The 233-block counts come from `docs/journal/2026-12-20-astra-codesign.md` C.10 and `carried-facts/results/R1-*.txt`:
  "[106866, 10244526, 1708133, 4704]", where 1,708,133 is exactly the candidate's long-visit count.

## 3. Charging: what the candidate did not charge
Prices are exactly the candidate's rows (`price_check.py` reproduces its table and sweep to 0.01 ms):

| row | price |
|---|---|
| CLMUL | 0.2961 ns |
| OP | 0.1898 ns (its labelled proxy) |
| MISS | 3.65 ns |
| L1B | 0.017 ns/B |
| settle, pf route model | 0.06916 ns/B |
| settle, settle_l1 | 0.095 ns/B |

### M1. Precompute over Open's entries
106,866 entries and 10,244,526 B instead of 64,073 and 6,788,630 B. This costs **+0.43 ms** on the pf basis and
**+0.52 ms** on the atlas basis.

### M2. Partial-chunk masks are not provided by the priced design, and their control flow is not priced
- The fold masks kept bytes in 1,962,735 partial chunks. The skip map is chunk-granular, so it carries no byte
  boundaries. The table charges one OP per folded chunk for "iteration + mask", plus one miss per u64 of the skip map.
- The candidate's own kernel-faithful verifier (`count.py` CHUNKVERIFY) iterates per **gap**, using
  `range(c0, c1)` with lo/hi masks. That is a variable-trip loop over 1,176,966 gaps (39% shorter than 16 B; 0.9% are 256 B or longer, spanning
  17 or more chunks), and the table does not price it.
- Cheapest construction I found (M2lo): each kept visit writes its two edge offsets into a per-chunk edge table
  (2 OP), and each folded chunk does one more lookup and AND (1 OP). The table reset is ignored. Cost
  **+1.34 ms** = (2 × 1,703,799 + 3,649,958) × 0.1898.
- The per-gap loop (M2hi) mispredicts on about half the exits: **+3.49 ms**.

### M3. Marker production at real LONG exits: reject-only evidence the candidate did not cite
The same premise was already tested by C.10 "R1, settle clean word interiors", STOPPED (settle.md levers table:
"Certified word interiors"). It certified clean LONG words at seal and skipped quartet comparisons on their aligned
groups.

| measured on the VM, first 117 Open (training) blocks, paired, default / JCC32 (`R1-ablate.tsv`) | cost |
|---|---|
| visit and mark, 835,689 visits | +13.74 / +7.05 ms = 16.44 / 8.43 local ns per visit; consumer ratio 1.253 / 1.157 (8/8 losses) |
| consult marks in the fused loop | +4.58 / +3.56 ms |
| dictionary scan, 4.93 M B | +1.68 / +0.96 ms |

- C.10's finding was: "The isolated dense-store price poorly models constructing sparse markers at real LONG
  exits." It also found that "the branch inside the CRC loop itself saved no median time even with the grants
  already paid for". C.10 warns against adding the three medians, so they are used here only through ratios, to reject.
- The candidate charges its marker plus record at **0.76 ns per kept visit**, using exactly that kind of proxy.
- The paired-ratio rule's optimistic projection is 1.157 × the pf spell_settle of 60.43 ms, i.e. **+9.5 ms** for
  marking alone (+15.3 ms on the default build). That exceeds the whole pf gross saving of 10.46 ms less its other
  charges.
- The R1 marker filled a byte mask, which the candidate's bitmap avoids. But M2 shows the candidate also needs
  byte-edge information, so the evidence transfers. It is not added to the corrected number below; it only rejects.

### M4. Notes, not charged
- **Atlas basis.** `settle_l1_byte` (0.095) was measured on 10t_stream ("spell_settle minus spelling"). On par_fused
  the consistent basis is the route model (0.0692), and the candidate itself is below the bar there.
- **Attribution.** The proportional saving model credits about 72% of the per-call table finish and the hit-path
  re-fold. These are the already-killed V2/V6 levers (9.5% and 11.5% of the VM settle,
  `docs/journal/2026-12-19-hot-loop-chain-settle-crc.md`). Under strict attribution, M4 is worth about ±0.5 ms.
- **Proposed next step.** The candidate's "single most informative next step" is "one paired native screen of the
  shipped fused settle against a skip-settle kernel (steps 1-3 above) on the same captured tiles". That screen
  would omit the seal-side and spelling-side costs (precompute, marker and record production, edge offsets) that
  C.10 found dominant. A valid screen must time seal + spell + settle in situ, with marker production inside the
  spelling loop.

### Corrected budget (x1 ms, `price_check.txt`)

| basis | saved | candidate added | candidate net | + M1 | + M2lo | **corrected net** | bar | net + M2hi instead |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| pf route model | 10.46 | 5.26 | 5.20 | +0.43 | +1.34 | **3.43** | 8.05 | 1.28 |
| settle_l1 (atlas) | 14.37 | 5.43 | 8.94 | +0.52 | +1.34 | **7.08** | 8.05 | 4.93 |
| floor | 6.78 | 5.09 | 1.69 | +0.35 | +1.34 | **0.00** | 8.05 | -2.15 |
| direct | 11.82 | 5.32 | 6.50 | +0.46 | +1.34 | **4.69** | 10.58 | 2.54 |

Implications:
- **Allowance per kept visit (atlas).** Clearing the bar allows 3.71 ns of added work per kept visit; the corrected
  construction needs 4.28 ns.
- **Break-even fused-settle price.** 0.0924 ns/B after M1 and **0.1019 ns/B after M1 + M2lo**. The atlas price is
  0.095 and the pf price 0.0692, so the mechanism does not clear the bar at any price in prices.md.
- **Whole LAM × g sweep.** The candidate's best values (9.12 at atlas) are reproduced. After the correction the best
  is **7.44 ms at atlas** (LAM 32, g 16); pf reaches at most 4.29 ms and direct at most 5.33 ms. At LAM > 16 the M1
  entry/content ratios are scaled from 12 blocks (`lam_ratio.txt`). Every configuration is below its bar.
- **Hole view (Tour->Output, pf).** Replaced 60.58 ms, bar budget 52.53 ms. The body is 60.58 - 10.46 + 7.03 =
  **57.15 ms**, over budget by 4.62 ms. On the atlas split the body is 53.50 ms, over by 0.97 ms.
- **10 GB/s.** Never: the ceiling is the whole settle, 14.5-19.9 ms, against the 69.74 ms needed. This agrees with
  the candidate.
- **Copy variant (C).** STOP confirmed (honest net <= 0.02 ms; conditional best 6.45 ms < 8.05). It was not re-derived.

## Verdict
- **Exactness:** holds. The CRC algebra, the black-box RLE1 scan with demotion, sub-tiles, and the skip map hold for
  LAM >= 15.
- **Charging:** two items are missing even at the candidate's own price rows. M1 is a count error: entries are per
  band, not per content. M2 is the partial-chunk mask and gap control flow. M3 is uncited, same-premise measured
  evidence of order-of-magnitude marker costs.
- **Corrected verdict: STOP** (par_fused at every basis, direct, and the copy variant). Scope: word-level settle on
  Open's tour with per-visit word terms, LAM 16-64 and g 8-32.
- **Reopen only on** an in-situ native screen (seal + spell + settle, marker production inside the spelling loop)
  showing at least 8.05 ms net at the i9 price. Either of two price conditions would be needed:
  - a fused-settle price >= 0.102 ns/B, with every other operation at the proxy prices used here;
  - or, at 0.095 ns/B, marker + record + mask production <= ~1.0 ns per kept visit (1.55 ns in the corrected model).

## Replay (from `rounds/R2/checks/settle-algebra/`)
```sh
python3 exact.py            # suites A-D, ~90 s: ALL MATCH (exact_full.txt)
python3 exact.py blocks 47 120 41 387 359 5   # chunk-mode W == stored CRC, 3 s (exact_blocks.txt)
python3 scope_counterexample.py               # LAM < 15 flip skip map breaks the CRC (scope_counterexample.txt)
python3 counts.py 47 120 194 85 5 41 359 367 305 321 399 387 > counts12.jsonl   # ~6 s
python3 lam_ratio.py > lam_ratio.txt; python3 price_check.py > price_check.txt
```
