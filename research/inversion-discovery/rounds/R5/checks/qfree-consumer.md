# R5 check: qfree-consumer (adversarial)
Status: FINAL (2026-12-24). Verdict: **STOP UPHELD, but as a price-hinged STOP, not an exact ceiling.** (B) is dead
robustly. (A)'s "exact ceiling 6.38 ms, band term cancels for any band price" is not a bound: a branchless 1b cursor
escapes it, and the ceiling-style figure becomes 8.86 ms (1.10 bar). The realistic (A2) saving is +2.65..+4.34 ms pf
(0.33-0.54 bar), still below 8.05. Scripts/outputs: `checks/qfree-consumer/` (sens.py, sens.txt, qfa_fresh8.jsonl).

## Question
Is the STOP for (A) inverse-G wiring and (B) the Q-free chase sound: decisive counts, ceiling rigour, model scope,
escapes?

## 1. Counts: confirmed on 8 fresh blocks (fit 11 27 45 61, held-out 225 246 263 279; none in the candidate's 23)
I reran the candidate's `qfa.py` unchanged (1.5 s). Results:
- bands equal Open on 8/8, and the 1b law holds on every row;
- segments = thin runs + straddles exactly;
- segments per thin run 1.00277 (candidate 1.00386), transitions per band 0.967 (0.977), band runs per band 0.735 (0.722).

The counts are stable. The duality (segments = (band ∩ thin run) pieces) is nearly tautological given the band rule,
and it is correct.

## 2. (A) ceiling: the band-term cancellation is an assumption, not a bound
The ceiling 6.38 = wiring rows + zero-fill + push_slow drops Open's wiring band term (3.11 ms) only because 1b's per-band
transition is *priced* at the same 3.76 ns. A ceiling needs 1b's band cost >= Open's, and nothing forces that. Open
pays per band for a loop setup and an exit mispredict. 1b can make the transition branchless:
- per segment: `remaining -= w`, `idx[c] += (remaining == 0)`, and reload (dst, remaining, codebits) from `band[idx]`;
- only straddles (0.28-0.39% of entries, 55,492 x1) need a branch, which costs 0.20 ms of mispredicts.

The band cost then moves into per-segment uops. sens.py results (prices.md s3/s4 rows, DERIVED 0.0391 ns/uop):

| (A2) variant | body | saving | bar |
|---|---:|---:|---:|
| candidate central (+8 uops, band 3.76) | 20.44 | +1.43 | 0.18 |
| branchless, +8 uops/seg (lean store + select/reload) | 17.53 | +4.34 | 0.54 |
| branchless, +11 uops/seg (always-masked tail) | 19.22 | +2.65 | 0.33 |
| ceiling-style (extra uops free, branchless) | 13.01 | **+8.86** | **1.10** |
| i9p wire_band 8.65 (i9p:5075-5082), branchless +8/+11 | 17.53 / 19.22 | +8.19 / +6.49 | 1.02 / 0.81 |

So:
- The "exact ceiling 0.79 bar" claim is wrong. The stop rests on the DERIVED per-segment uop pricing, which makes it
  price-hinged.
- The candidate's "i9p ceiling 6.19, band term cancels again" is also wrong: branchless, it is about 13.2 ms.
- The i9p primitive pair (0.214/8.65) sums to 12.85 ms of wiring, above the stage anchor 8.99 ms (prices.md s3,
  provisional). Under the stage anchor, the most 1b can remove is 8.99 + 0.35 + 0.15 = 9.49 ms. With at least about
  +8 uops/seg (4.5 ms) plus the re-read, snapshot and straddle costs (0.64 ms), the bound is about **4.3 ms (0.54 bar)**.
  Only the stage-inconsistent i9p band price reaches about 1 bar, and only at the low uop end, under the CONDITIONAL
  MTF allowance.

## 3. Composition with split-flatq
A2's MTF-side strip allowance is SplitMtf (#3800, measured 102.4245 -> 101.5305 ms x4 wall, 0.87%, about 2.3 ms
x1-equivalent).
- The candidate correctly attributes that gain to split-flatq, not to (A).
- Composed: at most about 2.3 + 4.3 = 6.6 ms < 8.05. That is an upper estimate, because FlatQ's part of #3800 is the
  very Q that (A) deletes, so the two overlap.
- Pass 1's thick path (9.14 ms) is not an extra A2 saving: #3800 measured what moving the split into MTF realises.

## 4. (B): robust
Even with zero LRU chase penalty, B2@8 costs 84.71 - 9.37 = 75.34 ms against 59.94 (-15.4 ms), using only non-ceiling
items.
- The 5-uop pointer floor in the 6.65 ceiling is generous: a merge of 256 sorted image lists against entry starts is
  at least a merge step, 1.07 ns.
- The table-size and residency facts (1.09-4.4x link bytes, everything above 256 KiB L2) are arithmetic on confirmed
  counts.
- No changed premise escapes it inside the scope.

## 5. Other checks
- The exactness, primary, periodic, RLE1/CRC and malformed-input handling are adequate.
- Lean was not rerun (not needed for the verdict).
- The +8-uop central estimate is reasonable but not a floor (store side +3, cursor +2..5, masked tail +0..3).

## Verdict
STOP upheld for both. (A) is a price-hinged STOP at best about +4.3 ms pf (0.54 bar) with a branchless cursor, not an
exact ceiling. The MANIFEST should record "ceiling 6.38" as "realistic <= 4.3 ms pf; ceiling-style 8.86 if per-segment
uops were free".

Reopen premise to add: a 1b kernel whose per-segment increment over Pass 1's thin path stays at 3 uops or fewer *and*
whose band transitions are branchless, or confirmation of the i9p wire_band 8.65 against the 8.99 stage anchor.
