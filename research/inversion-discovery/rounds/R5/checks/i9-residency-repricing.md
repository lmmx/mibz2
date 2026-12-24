# Check: R5 i9-residency-repricing (adversarial, build-free)

State: SKELETON (started 2026-12-24). Checker, round R5. Scripts and raw outputs in
rounds/R5/checks/i9-residency-repricing/.

## Question
The inventor claims (FINAL): P8-SIMD K-T stays CONDITIONAL (~1 bar at F), P10-SIMD K-T is CONDITIONAL at
0.9-1.6 bars (M-realised 34.7-40.8 vs Strips->Bands 39.79) and is "the best construction candidate on the i9";
everything chase-region is STOP on the i9; the only reversal channel is Open's chase L3 premium (12.52 ms x1).
Check: (1) exactness claims of the new composition (P10-SIMD K-T); (2) uncharged operations / free oracles;
(3) independent recount of decisive quantities on >= 3 blocks not used by the inventor (incl. held-out);
(4) recompute cost against the right hole budget with P9/P10 realisation evidence applied.

## Plan
1. Read the inventor's scripts s1-s7 and the base ledgers they cite (R4 simd-realisation, prices.md rows).
2. Verify the price rows cited (i9p line numbers) against map/prices.md.
3. Recount: links table sizes / L2 residency, piece-table size, class factors (s4) on fresh blocks.
4. Re-derive the P10-SIMD K-T ledger; apply P10.2/P10.4 realisation (per-band control, serial lookups).
5. Check the C1 chase L3-tier premium arithmetic and the "reversal channel" claim.
6. Verdict.

## Progress
(pending)
