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

## Progress (checkpoint 2)
- openc.py (Open construction from runs + p only) matches block-costs.tsv exactly (m, bands, short, long,
  steps) and the oracle tour (succ, word lengths, words) on 63, 248 (sanity.jsonl).
- rifc.py reproduces the inventor's static6 counts EXACTLY when only the mark is protected (b9 and all 8
  fresh blocks: removed, events, heads, content groups, long_after identical; inv_rif3_fresh8.jsonl).
- Exactness, decoder view (code test, 96 anchors protected, composite words built from code_word only):
  8 fresh blocks x Wmin {4,6,8} = 24/24 byte-exact, lanes accept with taken == m*, walked == |Y|.
- Code test vs oracle word test: negligible loss (removed -0.2..-0.5%).
- 96 anchors protected (the file's design; the inventor's counts protect only the mark): events +13..+41%
  per block, group parts and long composite bytes up (block 386: events 5,009 -> 7,043, long bytes
  62,404 -> 96,902). Avoidable only by a chase change (anchors chosen among kept rows).
- synth.py (synth.jsonl): the stated acceptance (taken == m* + 96-cycle) ACCEPTS a wrong tour on
  (A) a valid libbzip2 block u^6 (h = 960; all 6 in-group offsets of p) when RIF runs without the Q1
  gcd reduction, and (B) a malformed g = 1 multi-cycle L (L_A ++ stretch6(L_B)) even with Q1. In both,
  walked != |Y| (864 vs 5,664; 0 vs 120), so the one-compare repair catches them.
  Downstream: Open's settle path `complete()` returns RetryFromRuns when raw length != n
  (out_tail_tour.rs:142-148) and the no-settle path truncates + `repeat(n)` (W^inf cut at n, the reference
  semantics; out_tail_tour.rs:1951, open.rs:3247), so pf output stays correct; the file's argument is
  still wrong and the direct Program path (interval_rle row edits) is not addressed.
