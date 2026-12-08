claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: evidence branch oracle-crossing-realscan/run-20261207T082411Z.tar.gz (sha256 c5875361…6ceb56, pin c5ebbad4, 7 December 08:24Z; ready-tagged before Test and Miri finished on the owner's instruction, void if either fails at the pin); research/composition-probes/oracle-crossing-composition/realscan/findings.tsv; the frozen scorer reproduces outcome.txt

**What was asked:** what does restoring the real scanner, with its handoff to the workers inside the clock, cost in lead 10's faithful lending cell (78.39 ms, margin 5.49 ms), with construction and codes and order still supplied and MTF/RLE2 real?
**What I found:** VALID, SCAN-COSTS, and by far the largest restored cost so far. With the real scanner the cell runs at 149.87 ms (0 of 12 rounds under 83.88 ms; every round between 149.3 and 150.8 ms), against 78.52 ms for the control, which replicated lead 10 (11 of 12). Paired ratio 1.896 [1.868, 1.924], a median cost of 71.35 ms; DRAM falls 0.28 GB per decode (the replayed scan store is no longer read). The real arm's spread of 1.5 ms over twelve rounds is the signature of one serial stage setting the wall.
**What changed:** findings.tsv and this delta.
**What's next:** with everything downstream ideal or real-and-fast, the scanner alone sets about 150 ms; to cross it must reach about 78 ms in this cell, a cut of roughly half. That is now the binding seam ahead of lead 8's codes and order, which this run does not price.
**Caveats:** an oracle cell (construction and codes and order ideal); the scanner's 150 ms here is its pace when nothing downstream holds it back, which may differ from its share of the shipped decoder's 174.9 ms; the ideal-parts matrix found scanning and construction mask each other, so real construction restored next could change how much of this is visible.
