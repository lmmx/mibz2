# Check: cut-orbit-copy-lengths (STOP claim) — independent adversarial check

Status: COMPLETE. Verdict: **STOP CONFIRMED** (in the candidate's stated scope). Build-free.
Script/output: `checks/cut-orbit-copy-lengths-check/p1.py`, `p1.txt` (my own code; independent hash-based word
equality, cyclic tour from the loader; sa/T used only as analysis oracles to measure, as the candidate did).

## 1. Decisive count recomputed independently
Blocks 47, 5, 387 (R = Open retained, LIMIT 16 + p; twin(a) = W(a)=W(a+1) and piR(a+1)=piR(a)+1):

| block | m | P_1 (mine) | P_1 (candidate out_s23) | twins | row-adjacent twins | runs(L_R) | thin runs |
|---|---:|---:|---:|---:|---:|---:|---:|
| 47 | 65,112 | 49,725 | 49,725 | 15,387 | 15,386 | 49,635 | 49,762 |
| 5 | 118,570 | 52,673 | 52,673 | 65,897 | 65,893 | 52,312 | 52,844 |
| 387 | 204,281 | 125,843 | 125,843 | 78,438 | 78,435 | 125,442 | 125,923 |

Exact agreement on P_1 and twin counts; P_1 ~ runs(L_R) ~ thin runs, 16-40x bands. The "~#bands cut points"
premise is false, as claimed.

## 2. Rigour of the bound
P_1 >= runs(L_R) - pieces(tau) - 255: Q = stable sort of the retained subcolumn L_R maps a, a+1 to adjacent
positions iff L_R[a] = L_R[a+1], except a last-of-bucket/first-of-next-bucket coincidence (<= 255); with
pi_R = Q o tau, breaks(pi_R) >= breaks(Q) - breaks(tau) (break_comp, Lean). Sound as stated; it bounds the
cut set of pi_R as a self-map in R-order (any labelling), hence every offset-1 co-travel / cut-orbit scheme on R.
(It does not bound schemes on a different retained set or non-translation copies; scope says so.)

## 3. Price
Re-read price.py/price.txt: savings are credited at Open's pf prices (chase 1.433 + spell 1.1225 ns/visit +
9.43 ns per saved long spell) while new work is at FLOOR in the best cell — asymmetric in the candidate's favour.
Even so the best exact design is +6.12 ms (Lmin 3, no lane loss) < 8.05 bar; 2xFLOOR+LANES -10.3; NOMINAL -44.
The only passing cell (+11.3) is the ideal bound with free cascade/per-row records (#283's measured 3.2x cost).
Missing charges found: none that help the candidate materially; the uncharged items (copy commands in code
pages, segment-offset resolution at spelling time) only worsen it.
Possible omitted credit (changed premise checked): skipping wiring for rows that are neither chased nor walked.
Upper bound ~0.26 m x Open's wiring 9.0 ms ~ 2.3 ms, but the C3 walk and C1/C2 need those links (C1/C2 are fused
INTO wiring), so the real credit is smaller; even the full 2.3 ms lifts only the pure-floor no-lane cell to ~8.4,
which collapses under any realistic kernel factor (2xFLOOR -10.3). Not an escape.

## 4. Changed premises that escape
None obvious within the family. Escape requires a different premise: strand/Phi-phrase metadata arriving with
run records (#119 SA-sample price), or copies whose ends are LZ77 phrase ends (the central obstruction), as the
candidate states. Offsets d<=4 already measured (not worth walking).

## Verdict
STOP sound: decisive count exact, bound rigorous in scope, best realistic cell well below the bar.
Strongest objection: the FLOOR/no-lane cell is only 1.9 ms below the bar, so the stop rests on realistic kernel
factors and the measured lane loss rather than on a hard impossibility; it is a price stop, not a lower bound.
