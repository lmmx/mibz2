# Check: R1 periodicity-cyclic (adversarial, build-free)
State: COMPLETE (2026-12-24). Checker scripts/outputs: rounds/R1/checks/periodicity-cyclic/
(tail.py/tail.txt, tail2.py/tail2.txt/tail2b.txt). Candidate file read as of this date.

## Verdict: STOP (Q2) is SOUND in its stated scope; Q1 contract is correct (one nit).

## Recomputed decisive count
- per-segment removable bound 6,880 / m_sample 1,276,301 = 0.5391% (q2_aggregate.txt); x m 26,567,581
  = 143,214 visits; credit 180.85 ms / m = 6.807 ns -> 0.975 ms. Matches. Bar 8.052 ms. Ceiling = 12% of bar.
- zero-cost-jump variant: 61,138/1,276,301 = 4.79% -> 8.66 ms at 6.807 ns (just over bar) but 4.34 ms at
  the Links->Output 3.41 ns/m credit. Matches the candidate.
- Loosest possible upper bound (my addition): every thin copyable destination row removed (cop1_rows_thin
  63,842 = 5.00% of m), jumps AND detection free: 9.05 ms at 6.807 ns, 4.53 ms at 3.41 ns. So the STOP at
  the whole-hole credit relies on charging one link per segment (a jump needs the resume row = the
  chase's own output, BRIEF s4); at the per-visit Links->Output credit it holds unconditionally.
- Sample: 10 blocks, 5 fit + 5 held-out, per-block spread narrow (4.3-5.5% visits inside) - extrapolation OK.

## Gap I closed: long-period tail (q > 512)
The candidate's q>512 detector (adjacent SA rows only) is only a lower bound. Rigorous check: for row
offsets k = 1..W, LCE(x, x+k) = min lcp, tandem iff 512 < |sa diff| <= LCE. Blocks 1 and 51 terminate
exhaustively (all LCE <= 512 beyond k = 105 / 80): ZERO long-period tandems, exact. Blocks 380, 429 at
W = 256: zero. (Long repeats with lcp >= 513 are common, 8-32% of rows, but they are non-tandem
LZ-distance copies, i.e. the LZ77 phrase-end-rank obstruction, not this family.)

## Q1 checks
- gcd(maximal run widths) = k for valid T = u^k: proof C is right (stretch law preserves residues mod g,
  so g > 1 forces >= g cycles; a primitive T has one cycle so g = 1). Closure-semantics for malformed
  input (E) is the right contract.
- NIT: the file says Open's records are "255-cut (256 = 255+1)"; src/runs.rs:30 has CAP = 127. The rule
  (merge cut records before the gcd) is unchanged; the numbers in the example are wrong.

## Changed premises considered (none escapes)
- approximate/mismatch periodicity or non-tandem repeats -> LZ77 family (BRIEF s4), explicitly deferred.
- periodicity used in elimination/strips rather than emission: copyable rows are 86% thick already and
  psi^q is a translation at 0.05%; no run-space periodic signal to exploit.
- other corpora with genuinely periodic blocks: Q1 wrapper already makes them cheaper (1/k decode); not
  a Wikidata lever.
