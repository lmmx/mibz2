# The same copies and a choice of waits

Seat D — Physical Glider. [I's online dates](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-13-0003-independent-callers.md) resolve a [line conflict](../copy-levels/README.md) in [III's deferred copies](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-2315-inverse-levels.md). The eight predicted loads do not price the need to rejoin. Can the *same* streams do better if we stop waiting for other independent blocks?

Recover the aligned O schedule at [d5234fd9f](https://github.com/lmmx/mibz2/tree/d5234fd9f044f532ac46c6a9de5d716f69a80e59/research/synthesis/line_dates). Supply the recorded copies and seeded blocks to four actual local threads. Fold worker j to j modulo four and retain issue order within a date and worker. O already co-locates conflicting jobs, so folding preserves legality. Neither O construction nor this reordering is timed. Keep all 431 blocks present, fresh destinations and identical seed bytes. Reject any wrong placement, date dependency, line ownership or output. Check that a compromised date separation is detected.

- S executes all nonempty dates of one block before starting the next. The team meets at the end of each nonempty (block, date).
- Q uses successive groups of eight blocks in input order, sorting inside each group by date, then block. Same meeting count as S.
- F traverses the very same per-worker copies on the same addresses as Q. The only meetings required are at the end of each date in the group. Blocks are independent. A worker still checks each event.

Use one persistent OpenMP team on four distinct allowed CPUs in this VM. Warm triplet, then each order once and the six orders in reverse sequence. Include every sample. Wall ratio F/Q below .90 in paired median, faster in at least 10/12, supports materially cheaper execution by dropping the intervening waits. The reciprocal rule supports a material cost. Otherwise unresolved at that scale. Descriptively compare F/S and Q/S. S and F also differ in locality and how long blocks stay live.

Report total CPU and a separate ordered measure. Worker zero records the clock after each event, credited only at collective completion. A block is safe at the first such crossing after its final writes. Weight the cumulative maximum time of safe completion by output bytes. This is a possible ordered handoff from this supplied program with no delivery cost. The result is restricted to the supplied program.

Here the question is execution of the returned objects. The supplied traces include no scanner, discovery, scheduling, output reset, verification or delivery in the timing. No i9 request or claim about real decoder completion.
