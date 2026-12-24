# Check: compressed-permutation-ops (R1), independent adversarial check

Status: FINAL (2026-12-24). Verdict: **STOP CONFIRMED, within its stated scope** (one wording caveat on L1, below).
Script/output: `checks/compressed-permutation-ops/chk.py`, `chk.out` (blocks 47, 359, 85, 5; sa/lcp as oracles only).

## Recount (independent code, not the candidate's scripts)
| block | m | P_1/m (psiR strict runs + word cond.) | psiR strict/m | tour strict | isa strict | psiR asc runs |
|---|---:|---:|---:|---:|---:|---:|
| 47 | 65,112 | 0.7637 | 0.7637 | m-0 | n-0 | 310 |
| 359 | 80,037 | 0.5668 | 0.5668 | m-2 | n-1 | 785 |
| 85 | 101,980 | 0.5740 | 0.5740 | m-3 | n-0 | 832 |
| 5 | 118,570 | 0.4442 | 0.4442 | m-1 | n-1 | 1,144 |
Consistent with the candidate's C233 figures (P_1 = 0.5403 m; tour m-196; isa n-82; psiR asc 0.008 m). The word
condition almost never binds (P_1 = plain strict runs on these blocks). Decisive counts hold.

## Soundness of the bounds
- T1: correct. pi^lam carries a part onto itself by a translation, so the shift is 0 and pi^lam is the identity there. Cycle length <= q. A single cycle forces points; a periodic text gives the primitive root.
- T2: correct and trivial (interval growth). The multi-seed corollary leads to route F, which is measured (1.000 m ops), not proved.
- L1: the argument is sound as a LOWER bound. Element t+1 can be copied only if row[t] has an earlier-visited partner row[t]-d in the same piece, so the first-visited row of each piece forces a literal, minus cross-piece coincidences. The |d| window can only add literals, which makes it ">= P - coincidences". Measured P_1 - 900 shows the window barely binds. Caveat: "P in its coordinates" needs the qualifier *coordinates acquirable without the decode*. Conjugating by time gives P = 1. The candidate tested row, R-rank and (via census-tour qcoord) queue coordinates (0.5427 m). G is rigid (0.022 m) but not a self-map, and crossing Q per step is the chase itself.

## Escape attempts (none survive)
1. Other coordinates (queue rank, band/tower order): queue was already measured at 0.54 m. Bands are Open's own structure, whose per-row chase is the thing being replaced. No cheap coordinate with few pieces is known. Finding one is equivalent to the decode (time coordinate).
2. Larger d: L1 makes the literal count independent of d (~P_1), so savings are capped at about 0.46 m visits for any d.
3. Construction-time marking of co-travel pairs: D_d is local and cheap from links, but "partner visited earlier" plus source time is a visit-time scatter/gather. That is the twin-copy premise #283 (BRIEF s4) generalised. The charge is legitimate.
4. Non-translated / non-local resumes: correctly put out of scope (LZ77 phrase-end-rank obstruction).
Pricing: copies free would net about +38.6 ms (pf); the stop therefore rests on the copy/test charges (holes.py model). They are not
re-derived here, but even the candidate's optimistic oracle-test allowance stays under the bar (direct +5.86 < 10.58; pf -6.28).

## Verdict
STOP sound. The IMPOSSIBILITY label applies to T1/T2 and to the L1 literal floor. G2 is a price STOP, not an impossibility. Next step as the candidate states: combine L1 with
non-local resume cost in the visit-lower-bound lane.
