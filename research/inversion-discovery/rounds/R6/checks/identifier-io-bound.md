# R6 check: identifier-io-bound (adversarial)

Status: FINAL (2026-12-24). Build-free; scripts and outputs in `rounds/R6/checks/identifier-io-bound/`
(`recheck.py` -> `recheck.out`, inline script -> `recheck2.out`, `copies.out` from the candidate's own `idrand*.jsonl`).

**Verdict: STOP (scoped) CONFIRMED.** No I/O-complexity (AV / ideal-cache) bound on the identifier core can close
Links->Output (needs 15.07 ms) or ThinQ+Bands->Output (needs 18.35-21.59 ms). Closures 2-3 remain price-CONDITIONAL.
The secondary claim "Links closed for every realisable chain-follower" is an empirical, order-sampled result, not a
theorem, and should be worded as such.

## Recomputed counts (all reproduce)
- NI x1 = 11,467,407 (sum of `literal_in_streak_ge["32"]` over all233); max block 161,015; sum m = 26,567,581, so
  others = 15,100,174. Strata shares 0.717 / 0.224 / 0.059 (194 / 33 / 6 blocks).
- AV Theta expression F*max(1, log_{M/B}F) per block: 90,796 (0.5 B, L1) ... 928,982 (4 B, L1) transfers, 0.12-1.24 ms
  at 1.33 ns/line; blocks over M 31 / 233 / 1 / 31 as stated.
- Rooms: Links 15.07; TQB 37.91 - 13.85 - 26,567,581 x 0.2151 = 18.35; others x chase_k4 = 6.80; break-even
  0.722 / 1.007 ns per identifier byte. Cap-table rows reproduce (envelope +1.43 / +4.71; oracle Links -3.61;
  envelope + P10.2 -2.94 / +0.34; P10.2 exits 4.37-5.83).
- Probe prices: I@2B lockstep_unsorted cold 1.003 ns (11.51 ms); "warm" = compulsory misses re-priced at L2 not L3:
  0.906 (cand. 0.908); K@3B 1.054 (1.055); R@4B lanes12 1.347 (1.346).

## Adversarial points
1. **Theta without constants (nit, margin survives).** The table uses the AV Theta term, read-only, no output writes.
   An explicit attaining algorithm (in-cache: read table + write output; else multiway merge with ceil(log) passes,
   read+write each pass, + output) costs at most 0.47 / 2.62 / 3.81 / 5.01 ms x1 at 1.33 ns/line for 0.5/2/3/4 B at L1
   (0.36 / 0.74 / 1.29 / 2.10 at L2). Worst case 5.01 ms << 15.07: the STOP is robust by >= 3x. The candidate's
   "needs at most 0.008-0.081 transfers/byte" should read "the floor is at most the cost of an algorithm with
   <= 0.33 transfers/byte".
2. **Rigour of the STOP.** Sound: an I/O lower bound can never exceed the model cost of an algorithm that solves the
   task in the model; the in-cache/sorted algorithm exists for every compact table. The indivisibility caveat
   (Farhadi et al. 2019) is irrelevant to a negative of this form. Counting bound (0.07-0.26 ms) is arithmetically
   right but not needed.
3. **Scope.** Bound is for the identifier sub-permutation only, as W3-1 asked. A changed premise that could escape
   the STOP would be a whole-frame I/O bound (all rows/visits). Rough check: sort-based permute of all 209.7M rows at
   4 B costs 68.8M transfers (26 ms at seq 0.384, 92 ms at 1.33) and the AV Theta term ~17M (6.6 / 23 ms), but copies
   avoid most rows and D1 already lower-bounds the visits; not tested here, and not an objection to W3-1's STOP.
4. **"Closed for every realisable chain-follower" overreaches.** Only 6 orders x LRU/OPT were simulated; the random-
   target lemma fails on this corpus (candidate admits B1 is "measured, not proved"). The Links lower envelope stays
   +1.43 at cited control; closure there rests on applying P10.2 VM control (15-20 ns per streak exit), which is
   rejection-direction evidence as mandated. Label: closed for the tested order/table classes, conditional.
5. **Uncharged lockstep costs (direction: strengthens closures).** Dedicated cache (A1) ignores lane-state traffic and
   the W = 924-4233 open output streams (59-271 KiB of partially written output lines) that lockstep implies. Any
   charge pushes the TQB oracle knife-edge (+0.08) negative and shrinks the envelope; it cannot reopen a closed row.
6. **Copy hybrid inside the oracle class (checked, no escape).** From the candidate's data (12 blocks): >= 8 B LZ77
   phrases cover 18.6% of identifier bytes but meet them in 25,581 phrases, ~6.0 identifier bytes per phrase. Saving
   ~6 probes x 0.908 = 5.5 ns per phrase vs a resume acquisition (>= 1.33 hop + branch_miss 3.65 cited = ~5 ns;
   15-20 ns P10.2) plus parse knowledge not derivable from runs: net <= ~0 at cited prices, negative realised.
7. **Minor.** 21.59 (core alone, identifier wiring only) and 18.35 (all wiring) are both used; consistent once read
   as different thresholds.

## Result for the principal
- exactness: holds (bound, not decoder; oracles used only for counting; primary row / periodic / RLE1 / CRC handled
  by D1 unchanged).
- decisive count right: yes (AV <= 1.24 ms Theta; <= 5.01 ms with explicit constants) vs 15.07 needed.
- STOP for an I/O-complexity closure of W3-1: confirmed. Closures 2-3: price-conditional; Links "closed" only for the
  tested chain-follower classes with P10.2-realised control; TQB oracle knife-edge.
