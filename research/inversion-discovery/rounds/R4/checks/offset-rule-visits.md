# Check: R4 offset-rule-visits (adversarial, independent)

State: RUNNING (skeleton). Build-free. Scripts/raw outputs: `rounds/R4/checks/offset-rule-visits/`.

## Question
Independent adversarial check of rounds/R4/offset-rule-visits.md:
1. a0/a1 STOP (oracle-free keys lose containment) — is the arithmetic right, is the scope honest?
2. Lemma T (bookkeeping-free S_B IMPOSSIBILITY) — sound? any free oracle?
3. Lemma L2 (chase-time skip dominated) — sound?
4. RIF CONDITIONAL ~1 bar — exactness (primary row, periodic, RLE1 seam, bucket boundary,
   twin test realisable = code equality vs oracle word equality), uncharged operations,
   independent recount on >= 3 fresh blocks (incl. held-out), cost vs right hole budget with P9.

## Plan
- Read candidate scripts (common.py, rif*.py, price2.py, defs*.py, RifMerge.lean).
- Re-implement RIF independently from runs + p only (no sa/T except for verification).
- Recount on fresh blocks not used by inventor (inventor used 9 57 99 143 178 206 237 280 342 380 413 427).
- Recompute ledger with P9 realisation evidence.

## Progress
(pending)
