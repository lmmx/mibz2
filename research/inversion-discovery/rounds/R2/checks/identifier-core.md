# Check: R2 identifier-core (STOP claim) -- FINAL, 2026-12-24

**Verdict: STOP upheld, but it is a PRICE-CONDITIONAL STOP, not an impossibility.** The candidate's own
framing ("STOP at current prices", reopen condition) is correct; the headline "impossibility"-style ceiling is
the only rigorous bound.

## What I checked
- Recomputed D2 rA_id net from price.out line items at word_copy_le16 0.48/0.52 (prices.md row i9p:4975):
  opt -6.43, meas +9.60 (file: -6.42/+9.59). Bar -8.05 (prices.md s2, 107.65-99.60 = 98.66-90.61). Agrees.
- d2counts.py method: K, stretches (tour-order runs of K, tour starts at p not in K, asserted), zlit,
  unit-size classes -- method sound; counts reproduce census-tour 2.2 (I = 11,467,407).
- Exactness: subsetTour_bwt on N subset R with p in N, first-return-of-first-return, orbitOutput_conj,
  spellTape_merge_two; p excluded; fallback to Open; periodic contract applied first. Sound.

## Corrections (none flip the verdict)
1. meas column is pessimistic by design choice, not price: it uses branchy refill (9.54) and branchy second
   code (6.22) while opt uses branch-free ESTIMATEs. Same branch-free design at the 10T ESTIMATE 0.15:
   meas = +9.60 - 15.76 + 2.89 + 1.10 = **-2.18 ms** at 0.52 -> still fails. Meas break-even becomes
   ~0.82 ns per literal visit (not 1.42).
2. Unit copy can be branch-free (always le64_avx2 0.90, i9p:4996-5004): saves ~0.46 ms opt -> -6.89, still
   short of -8.05. Branch-free non-literal K dispatch is not clearly cheaper (needs an unconditional 16 B
   copy per K hop, no catalogue row, ~ same 2 ms).
3. Opt break-even 0.563 ns lies INSIDE the reject-only VM band 0.466-0.667 and below the stale split 1.121
   (prices.md s3 row 69/line 78: stale, "ranks ideas, does not size a saving"; put_byte 0.085 i9p:5033-5047 is
   an even lower candidate). So D2 opt is undetermined by current evidence; meas fails across the band.

## Escape premises considered
- The load-bearing positive (-8.98 ms hop work) is from contraction ORDER and N-table SIZE (S12 controls:
  random -2.45, tour -6.57), not from identifier-ness. A K chosen to maximise co-travel/minimise units is an
  unexplored premise, but it is model-only (allowance A1, fully associative LRU, no hardware run) and its
  relatives (Selective contraction + Open fallback, stops-ledger H:219-223, measured 1.289-1.384x) were
  rejected on hardware. Not an escape at the cost-bound stage.
- Ceiling (I's floor, P6) 7-14 ms Links->Output, <= 23 ms Runs->Output: <= 1/3 of the 69.74 ms need. Rigorous
  in its scope (every op for I granted at floor).

## Decision data for principal
Agree with the candidate's next step: one native paired measurement of shipped spell_settle cost per
literal visit (D0 pack8 arm on S12). It decides D0 (-10.6 vs -0.8), D2's opt reopen (>= 0.563 ns), and the
meas reopen (>= ~0.82 ns with branch-free refill).
