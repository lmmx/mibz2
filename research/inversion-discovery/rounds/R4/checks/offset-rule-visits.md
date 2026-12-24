# Check: R4 offset-rule-visits (adversarial, independent)

State: RUNNING. Build-free. Scripts/raw outputs: `rounds/R4/checks/offset-rule-visits/`.

## Question
Independent adversarial check of rounds/R4/offset-rule-visits.md:
1. a0/a1 STOP (oracle-free keys lose containment) - arithmetic, scope.
2. Lemma T (bookkeeping-free S_B IMPOSSIBILITY) - sound? free oracle?
3. Lemma L2 (chase-time skip dominated) - sound?
4. RIF CONDITIONAL ~1 bar - exactness (primary row, periodic/multi-cycle, RLE1 seam, bucket boundary,
   realisable twin test = Open CODE equality vs the inventor's oracle WORD equality), uncharged
   operations, independent recount on fresh blocks (fit 63 128 190, held-out 248 321 386), cost vs the
   right hole (Links->Output, bar 8.05 pf) with P9 realisation evidence.

## Plan
- Own decoder-view implementation: Open's arena/elimination/seal from runs + p only (mirror of
  map/open-structure/verify.py), real codes (literal = byte, inline = fresh per band, long = dedup),
  links = code|succ; RIF on links; exactness replay spelled from codes (T only to compare).
- Lane simulation with Open's 96 anchors (out_tail_tour.rs:978 `(root + i*m/N) % m`, :1585 `taken != m`).
- Synthetic multi-cycle / periodic inputs for the acceptance test.
- Ledger recompute: C1 unit (catalogue cmp32_avx2 unit = per input u32, ms_233 4.262 = r x 0.2815),
  composite construction per part, events with P9.

## Early findings (to be confirmed by scripts)
- F1 (exactness argument): the file claims "a fully removed cycle is caught by taken != m*". False:
  a cycle with all rows in Y contributes 0 to m* = m - |Y|; if it carries no anchor, taken == m* holds.
- F2 (price unit): cmp32_avx2 is priced per input element (catalogue ms_233 4.262 ms / 0.2815 ns =
  15.14M = r runs scanned), so a scan over m links costs m x 0.2815 = 7.48 ms x1, not
  (m - twins) x 0.282 = 4.19 ms.

## Progress
(pending)
