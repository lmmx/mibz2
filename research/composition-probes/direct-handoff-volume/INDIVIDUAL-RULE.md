# Does a cheaper group hide an expensive member?

26 December. The combined [high overlap](DENSITY-COST-RULE.md)
profile is 0.951 / 0.939 of control instructions, 0.908 / 0.899 in
the charged count, across 22 members. The weighted groups and
the [original two files](S-COUNTS.md) improve too. A complete
group can still hide blocks that cost more than before. The same
classification could fail as a predictor of *individual* costs.

Retain each recovery in all five existing comparisons. Use
the same staged images and streams. Add one Callgrind 3.24
`--dump-after=*handoff_wire*` to the original collector so the
branch predictor and the decoder's scratch survive from member
to member. [Callgrind](https://sourceware.org/git/?p=valgrind.git;a=blob;f=callgrind/callstack.c;hb=VALGRIND_3_24_0)
dumps before turning off collection at the exit. Check every byte
and that the sum of parts and final drain reconciles to each of
the five original event totals. Require a single boundary per
nonempty dump, original order, corresponding old or vector writer
and the expected recovery call count. A mismatch needs a documented
explanation and a working validation before interpretation. No
selecting the more favorable of two observations. No timings.

* U = Ir + 12 × Bcm. Report every nondecrease in Ir or U, with
  count, worst ratio, total positive cost increase and total
  within-layout saving. Report ranges and median. Reconcile total
  net credit from expensive and cheap members. Count the intersection
  and union of nondecreases across layouts. Use the recorded
  membership for L, M and H, including later capture failures.
* Expect **no nondecrease** in either score on the 232 changed
  ×1 blocks or the 193 changed held blocks. In each expect at least
  90% with U ratio below .85 and the ten largest absolute savings
  to account for under 20% of net U saved. Expect H to have at
  least one instruction nondecrease in each layout and at least
  one U nondecrease in one or both layouts, with worst ratios below
  1.3. Expect none in L. No prior on M. A failed prediction is
  evidence on this stress grid. It does not rewrite the registered
  hardware decision.
* The set of 100 used for costing is the one paying for recovery.
  This remains so even when a different front ultimately produces
  the result. Do not use any block list in decoding or routing.
  A decrease in these counts establishes neither a saved microsecond
  nor a shorter wall-critical job.
