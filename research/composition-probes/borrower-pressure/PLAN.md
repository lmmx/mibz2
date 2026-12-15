# Is the worker walk a sufficient price for the borrower?

Secondary analysis only, written after reading the original registrants'
reports and source, before inspecting new caller reductions. One bounded
90-minute investigation starting 17:22:37 UTC on 12 December 2026.
No new runs. No changed verdict or adoption. Skip any archive whose
receipt chain, host, complete grid, controller pin or frozen score fails.
No silent substitutions.

- Primary archive. pool-contention-combined at 298f8ee8c664c2653cb5a77dcd30815408debff1.
- Replicate the natural window contrast separately in pool-thread-counters
  at 5ba9b1e5e4313f9ad10749f0871fe62abec3edc3 and pool-contention-competitor
  at 199156f1e3662b24cdad792d885efd62893df2f1. Neither replaces the primary.

All are supplied construction on pinned Wikidata ×4, whole-block pool,
nine workers, fold every byte in one ordered borrower. Compare 36 places
(P) to nine (B). Include all artificial pressure arms in the two injection
experiments. Use the twelve rounds of each H1, H2 and H3 set separately.
H1 wall is the elapsed result. Use summed measured main-thread cycles
divided by 4.905 GHz for caller core-ms just as for the worker walk.
It includes user and kernel time on the thread, parallel worker management,
delivery and synchronisation, including aggressor join. Do not equate this
with time in the fold or with time waiting off CPU. Compare instructions,
actual cycles per counted second, H1 stalled cycles and H2/H3 line counts
to distinguish extra work and transport. No attribution of a counter to
specific addresses.

In the primary study two of the nine-place injections attained worker
invert L3-miss stall comparable to P. Assume a single linear transfer
of the price from the worker to the borrower. Within each H1 round let
X denote summed worker invert L3-miss stall cycles, Y main cycles. Fit
the line through B and P. Predict Y of cap6+write and read+write by

    Yhat(A) = Y(B) + (Y(P)−Y(B)) (X(A)−X(B)) / (X(P)−X(B)).

Withhold this test if any denominator is nonpositive. No fit to the
two withheld injections. A material common miss requires for BOTH
injections a median signed residual of magnitude at least 5 core-ms
in the same direction and at least ten of twelve of that sign in
each. Otherwise report unresolved, including isolated misses. Report
median and sorted values 3 and 10, changes in caller instructions and
demand misses, and the actual wall contrasts. Do not infer locality from
instructions alone. Separate the effect of window width on call cost
from cheapness of the bytes on a different delivery path.
