claim: pinned4-lazy-retune-0526
by: claude-code
outcome: partial
evidence: PR #3312 merged e1599add5b441709e884e18c76db3e829166fe42 at head ac170ff0; independent C6 review 6328068709 (instance 810ba3f1b14b3715, FIT TO MERGE); CI green at the exact head

**What was asked:** carry the pinned-4 lazy 3/12 ADOPT to production for 0.5.26 (stop test frozen on the card).
**What I found:** steps 1–3 are complete. The retune is #2703's code exactly (the reverse of #2709), and it merged after an independent C6 review that re-verified the bundle and re-ran the tests. CI was green at the exact head. CI's paired bench was neutral, as expected, because the trim reads only the i9 pinned to four cores. Every output was byte-identical, Wikidata 4T was 0.983 [0.969, 0.997], and random 2T was +1.7%, a secondary cell on unchanged code off the i9.
**What changed:** master `src/parallel.rs` and `tests/service_default.rs`, plus `bench/moonshot/Cargo.lock` (mibz2 0.5.25). The card goes to `blocked` with `successor = "release-0-5-26"`: the remaining gate is that release's own.
**What's next:** the frozen stop test is met only when (a) a §3.5 VALID PASS on a candidate containing `e1599add`, judged against 0.5.25, is followed by a published 0.5.26, or (b) that preflight FAILs on text 4T (the known risk cell; 0.5.24's was 1.0373). In case (b) the retune is reverted byte-identically and not re-run. `release-0-5-26` carries both, and its holder marks this card done (or records the FAIL and revert). Note for that card: the pinned-4 figure in its `why` is 0.5.24's 0.7749. The 0.5.25 evidence this change ships on is 0.6707 [0.6604, 0.6812].
**Caveats:** no physical measurement of the merged head yet. The adoption rests on the 0.5.25 recalibration at `a69b94ad`.
**Incidents:** none
**Utility:** 3 | a frozen −33% Wikidata wall (pinned 4T) adoption is now on master for 0.5.26.
