# R8 check: intra-block-chains (adversarial)

State: FINAL (2026-12-24). Checker, build-free. Verdict on the candidate's STOP: **STOP confirmed and
strengthened.** The candidate's select-load census is optimistic. That changes its floor corner from a pass to a fail
on kill line 1.

Scripts and raw outputs are in `rounds/R8/checks/intra-block-chains/`:
- `chk.py`: own F4 packing, own decode orders, own restricted greedy LZ, own census;
- `out_{a,b,c}.jsonl`, `agg.py`, `agg.out`;
- `price_chk.py`, `price_chk.out`.

Blocks: 12, 57, 171 (fit) and 231, 299, 388 (held-out). All are fresh: none is in the candidate's set or the R5
ranker's. Block 34 was run once to reproduce the candidate.

## What reproduces
- **F4 bytes and the restricted LZ.**
  - Block 34 matches exactly: 239.5 KiB and 4.377 B/run; seq z 22,457; M2C16K1024 z 22,967 (= 1.0227 z).
  - Nearest-decoded-row loads match: min / blind / max 1.204 / 1.475 / 1.745.
  - On the fresh blocks, F4 is 4.14-4.44 B/run. Pooled M2 nearest-row loads are 1.184 / 1.431 / 1.679, close to the
    candidate's 1.156 / 1.363 / 1.570.
- **psi identity** is asserted on every row of every block (own code).
- **Source/target byte.** At every select the source pre-row and the target pre-row carry the same F-byte (asserted).
- **Lean (`TauFirstVisit.lean`).** It checks with exit 0 under the pinned v4.37.1 toolchain. It is correct but nearly
  tautological: B2 in any tau order follows directly from the decoder contract. I accept the count r - 1 =
  15,141,369 x1.
- **Ledger arithmetic and price rows.** I re-derived them; they are as cited:
  - pass1_thin_run 0.86 (i9p:5167);
  - psum_avx2 0.296 and cmp8_ssse3 0.175;
  - rand_hop_mlp_open_l2/_l3 1.33 / 4.45 (i9p:4961/4968);
  - seq_read rows (i9p:4874/4881).

## Decisive objection: the load census uses an unrealisable hint
The candidate counts window loads from the **nearest row decoded before on each side** of the target pre-row y. Its
own mechanism (M1, "the strand state carries (row, line, slot, Fbase, Fend) of the source pre-row") predicts from the
**actual copy source's** pre-row x_{s'}. That row is at least as far as the nearest decoded row, and in practice much
farther.

The candidate presents 1.156 as the "floor" and 1.363 as "central". But reaching the nearest decoded row is exactly
item U's "source discovery" (all-row inserts >= 140.5 ms, R5). So both numbers assume an unpriced index.

I measured the actual source pre-row at every first-visit select. The setup is the greedy decode-order-restricted LZ
whose z the candidate charges, M2C16K1024, with the same predictor and galloping rule. Pooled over 6 fresh blocks:

| hint available to the select | loads/select | select excl. misses (LS 2.07, CA 0.05) |
|---|---:|---:|
| nearest decoded row (candidate floor; needs item U index) | 1.184 | 2.50 |
| actual source pre-row (mechanism as stated) | **5.28** | 10.98 |
| actual source + 3.4 KiB dir512 (candidate's tier-2), best of the two | 2.62 | 5.48 |
| actual source + 27 KiB dir64 (1 entry/64 rows), directory load = 1 lane-step | 1.75 | 3.67 |
| same, directory load FREE (CA, favourable; its extra L2 footprint is also unpriced) | 1.31 | **2.76** |

Why the actual source is far:
- 57.9% of first-visit selects occur with <= 2 bytes left in the phrase.
- 29.6% occur at the phrase's **last** step (rem = 1). There the source and target suffixes share only one byte, so
  the source row is just "somewhere in the same byte bucket": 11-13 loads.
- Selects with > 8 bytes left cost 1.37 loads, near the candidate's model.
- B2 forces these phrase-end selects anyway (they are first visits). No parse removes them, because every phrase has
  a last step.
- Only 50.7% of selects are 1-load. The median line distance is 2-3.

## Corrected ledger (`price_chk.out`; non-select rows unchanged from the candidate)
- **Kill line 1 (select > 2.5 ns) is hit at every corner by every realisable hint.** The best is 2.76 ns, with a free
  L1 directory under a CA. The candidate's floor pass (2.44) relies on the nearest-decoded-row oracle.
- Subtotals before acquisition, against A_10 = 72.01:

  | hint | floor | central | pess |
  |---|---:|---:|---:|
  | dir64, load priced | 80.6 | **110.2** | 161.6 |
  | dir64, load free (CA) | 66.8 (residual +5.2 ms = 0.88 ns/phrase, for all of item U) | 93.2 | 140.0 |
  | mechanism as stated | 191 | 246 | 334 |

- The candidate's "floor 62.05, residual 9.96 ms" is therefore not a realisable corner.

## Other checks (no change to the verdict)
- **Model breadth.** The STOP is scoped to one-sided gap-arithmetic copy decoders with single-line selects. Two
  escapes are outside that scope; neither is shown cheap:
  - a decoder that takes phrase-start rows from the parse (not a select, so outside the Lean contract) moves the cost
    into acquisition, item U;
  - batched or sorted selects across 1024 chains would need a merge over ~r lines per round across ~r/K rounds, which
    is worse.
- **Central crossings.** The central row charges dpc0 crossings (+0.097 r) while charging LZ77 copies, which is
  inconsistent. LZ77 would add +0.362 r. This is optimistic, as the candidate itself notes, and only strengthens the
  STOP.
- **Miss model.** It counts table traffic only and omits output, source and directory traffic. That is favourable to
  the candidate.
- **Exactness, malformed input, RLE1/CRC and periodic blocks.** The arguments are sound in scope. The stitch's
  one-K-cycle, sum-n and length checks route crafted multi-cycle L to the walk. Nothing here needs correction.
- **Positive sub-results.** (a), (b), (c) and (d) stand. (a) and (b) are verified on fresh blocks.

## Reopen line (corrected)
The candidate requires <= 1.15 loads for parse-chosen sources. In addition, a reopening must supply a hint that
reaches the nearest decoded row, or the target line, in <= 1.15 loads **at phrase-end selects**. That hint must be
priced inside the residual. Measured: no hint below the 27 KiB directory reaches even 1.31.
