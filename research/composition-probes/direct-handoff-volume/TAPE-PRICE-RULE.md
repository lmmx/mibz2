# Pricing the repeated initialization

26 December. A **paper** follow-up to the [observed carrier
orders](RECYCLE-RULE.md), assuming the original decision clears.
Default data are known. At ×4 and request ten that control used
44 carriers, 152.22 MB of fill and 19.45 MB sum of largest tape
requests. The non-Programs there are all short. Expect much more
sensitivity to policy on the other files. No decoder implementation,
sorting of jobs, input recognition, clock, or change to any verdict.

Searches at `a60552acc` include `memset`, `zero-fill`, `scratch reuse`,
`runt-ll-memset`, `fill-free-construction`, `carrier reuse`, `pre-buffer`,
`preserve initialized`, `tape refill`, `separate buffers` and
`capacity reuse`. Earlier work covers construction `out`, the links
table, a single-thread small-route alternative, and separately allocated
flat tapes. Keep all existing stops. See
[construction](../../explorations/fill-free-construction/README.md),
[pooled census](../../explorations/pass1-out-zero-audit/REPORT.md),
[serial small route](../../explorations/runt-ll-memset/README.md)
and the [flat tape](../compact-flat-production-port/README.md).
Here the active `pre` is a *different vector in the direct queue*
and the tape is already paid for. The working question is the
price of **retaining its initialized length** between jobs.

## Calculations, conditional on these orders

1. Bound how many of the filled byte positions are then actually
   written as tape by the same Program. All live codes occupy
   distinct two-byte positions in that buffer. The conservative
   lower bound is the excess of live tape over the old length
   whenever it grows, with an upper bound from the smaller of
   live tape and growth. Require both bounds to respect page
   storage. On each ten-request ×4 call expect ≥55% of initialized
   bytes to be rewritten immediately, ≥50% on the long prefix.
   No equality of replacement or traffic follows.
2. Separate short non-Programs only, as a counterfactual on **observed**
   successful routes. Use a second length per carrier for non-Programs
   with `pre` ≤4,096 bytes. Other jobs use the first. Study sensitivity
   at 1,024 and 65,535 as well as full separation. Keep large
   non-Programs overwriting the first length under each finite cutoff.
   Never change the order, lifetimes or code counts. Charge all new
   Program growth. Record changed tape origins (backwards from
   `scratch.len()`), maximum extra simultaneously retained lengths
   at per-carrier high water and inaccessible cases such as refusals.
   Bound the extra slot by 4 KiB per carrier plus a vector descriptor
   per carrier. No assumption that a Rust allocator gives exact capacity.
3. For the four ten-request ×4 cells, predict 4 KiB saves ≥100 MB
   each, all finite thresholds agree within 2 MB, <64 KiB additional
   short lengths altogether, and >50% of the live tape shifts relative
   to its buffer. Predict the long prefix permits only <15 MB of
   additional small storage but ≥100 MB of savings, with finite vs
   full separation differing by >1 MB. Compare against held 256 where
   multiple initial buffers can dominate. No rounding before decisions.
4. Keep `CostPlanner(release="0.5.35")`'s 0.045 ns per *filled* byte as
   a transfer sensitivity only. It is a 1T intercept, not a direct
   price on these ten workers. Show the entire charge for current fill
   as a generous ceiling at that price. Stress half and double. For
   the 4 KiB paper case debit 8 ns per plan for classification, 20 ns
   per small job for managing the carrier, 500 ns per small slot plus
   1 μs per ceiling 4 KiB page of additional short lengths counted
   separately by carrier. Charge 0%, 50% or 100% of removed store
   cost as displaced to the next writer. Use the middle case as a
   sensitivity, not a new observation. Apply the original overlap
   discount once to positive net. Predict 0.10–0.40 ms adjusted in
   that middle case on ×4, no scenario at the original price reaches
   1.0 ms adjusted. Report signed losses. No claim about real
   allocator, page, layout or stale-byte behavior.
5. Check every trace's exact cross-worker payload and tape against
   the earlier count-and-output bounds. Do not assign the difference
   between trace schedules to the writer or extrapolate these
   fractions to the hardware. A miss in any validity check leaves
   the affected price unknown.
