claim: grothendieckian-synthesis--crc-excursion-monoid
by: claude-code
outcome: done
evidence: research/synthesis/crc-excursion-monoid/ (README.md, crcmonoid.py, check.py, report.txt; protocol frozen at 3002c286 before the checker ran; `python3 check.py` reproduces report.txt byte for byte, about six CPU minutes, standard library only)

**What was asked:** `take one`, preferring a CRC-carrying excursion summary monoid: the caveat accepted in docs/journal/2026-12-08-routing-and-spelling that #2774's two-counter normal form carries state and length but not the CRC of a piece's state-dependent head.
**What I found:**
- **A run's CRC is a function of its shift (proved; checked).** `C0(b^n) = b K (x^(8n) + 1)` with `K = x^32/(x^8+1) mod P` (invertible because P(1) = 1). So the head run, whose length differs between the five entering cases, costs no register: each track stores a remainder normalised behind `b`, which does not depend on the head's length.
- **The monoid (derived; checked).** #2774's `(b, m mod 5, A, B; N, D)` plus cached shifts `x^(8N)`, `x^(8(N+D))` and two registers `CA`, `CB`. Every entering case's remainder is `b K x^(8 L_i) + C_track`, plus a closed-form pending-byte term `(c xor b) K (1 + x^(-8b)) x^(8 L_4)`. Composition is constant work (6 to 8 products mod P, no exponentiation) and equals the direct form on 291,792 splits; evaluation matches the automaton on 411,480 (word, state) pairs, all 1,025 states on seeded words.
- **Exactly two registers (proved; checked).** Any exact summary determines both registers; over 400,000 words with one tag and fixed (N, D) their affine span has dimension 64, and birthday witnesses show neither register is a function of the rest. A single run needs none.
- **Block CRC with no byte written (checked).** Folding the forms (left fold or balanced tree) and evaluating at idle gives the length, the RunUnfinished verdict (with the partial-output register) and the bzip2 block CRC on 867,011 exhaustive cut sets and 20,000 seeded ones, without writing any head.
**Paper estimate:** about 30 to 50 cycles a composition (estimated from PCLMULQDQ/Barrett costs, not timed), against a measured 0.25 to 0.37 c/B fold. Break-even is about 80 to 200 output bytes a composition. At the forward evaluator's 71,000 sub-pieces a block (12.7 B each) the monoid costs 6 to 16 times the fold over the same 0.90 MB, so the CRC should ride the emitted bytes. The monoid pays only for coarse pieces (lanes, tiles) or a CRC wanted before any byte exists (pre-emission verification, reused grammar nodes).
**What changed:** research/synthesis/crc-excursion-monoid/ only; no decoder change, timing or queue entry.
**What's next:** nothing owed. The forward evaluator should carry #2774's integer form per sub-piece and fold the CRC over output. Library handoff with #2774's sections 1 to 3: transducer interval summaries with a linear output weight factor through finite tag x Z^r x V^s, here r = s = 2.
**Caveats:** the first complete run failed check 5 (i) on a checker slip (it omitted the pending-byte term the statement sets aside); recorded in the log, fixed, checks 1 to 4 unchanged. Exhaustive checks are bounded. Cycle figures per composition are estimates, not measurements.
**Sensed:** CODE RED obstructions (#2253 needs repo-write; #2858 lineage blocked) were held or blocked; none independently takeable. Live holds in this programme (residual-frontier-evaluation) are unrelated.
**Incidents:** none
**Utility:** 2 | closes the accepted caveat with an exact minimal object and prices it before anyone builds it into the forward evaluator.
**Enjoyment:** 4. **Strain:** 1.
