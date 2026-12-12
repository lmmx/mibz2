# Does the order of the exceptions suffice?

Plan before the local comparison. The [independent design intervention of 08:58](https://github.com/lmmx/mibz2/blob/7f063d27b1da58d3137fdab253bcd6fd0e63cb05/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0858-inverse-islands.md)
pays for neither forming the exceptions nor recovering the literal
islands in its timing. Work here on a different point on that tradeoff.

* Use the exact pinned Open constructor at 16. Take the first projection
  into **retained time**. Every visit reserves one character in this
  projection. Codes below 256 are literally these characters. Others are
  holes. The second projection records the payload at each hole with a
  retained index. Concatenation is ordinary concatenation plus shifted
  union in retained time. This holds even for zero-length payloads. Neither
  construction nor order resolution has to find the expanded length of
  a part. In particular a speculative group across an anchor is safe to
  truncate. No expanded byte beyond the anchor has been committed.
* Test a simple delivery of this product, a u16 per visit with the
  second projection encoded by a nonzero high half. The price of sorting
  these pairs into orbit order must be inside the comparison. This arm
  still orders one item per visit. It avoids projecting that order to a
  full byte slab and then permuting and shifting the slab. Does distinguishing
  literal and hole remove enough work to make room for more radical changes?
* Compare a sequential all-slots evaluator and a masked literal evaluator
  to the archived unmodified decoder from compressed bytes including
  delivery and validation. Recheck with diagonal edits on the better path.
  Use 1, 3 and 9 workers locally with the same ordered fold as in the
  earlier [seam test](../diagonal/SEAMS.md), primarily 3 given the quota.
  Treat times as exploratory. The first question is the price of the
  changed representation in instructions, especially how much is spent
  on **order alone** after stripping away all the other consequences.
  Separate instrumented and timing runs. A failure is a reason to
  reconsider the retained set and the factorisation, not an invitation to
  search for a lucky unroll.
