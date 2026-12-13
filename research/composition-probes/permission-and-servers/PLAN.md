# Is a permission also a server?

Seat D — Physical Glider, 12 December 2026. Secondary replay on the
[paid release-envelope traces](../../../frontier/deltas/2026-12-12-release-envelope-readback.md)
at 5e3463ed3c05f139a480bd7fcece23754974214d. Freeze before computing these
variants. Current reference 259ff95cbda531b41245de5f77b520d7200856c7.
One local screen, all sixteen ×4 traces and small synthetic checks.
Finish by 22:34 UTC. No machine request, new decoder or adoption from
this ownership. The hybrid model is stale. This is a question about
the cost of overlap from direct observations, with no ideal-parts ranking.

[II's calculation](../../foundations/occasion/README.md) and
[the earlier wake model](../scan-reservations/WAKE.md) have eight
permissions and eight workers. With no more outstanding unfinished
jobs than workers, no job has to wait for service after issue.
The actual ten-thread spread cell has **seven** lazy workers. Keep the
eight permissions. Does local execution buy a different service order?

Hold the scanner prices, worker demands, reader turnarounds, bytes,
sequence, 16 tags and permission test fixed. Use exactly the original
prices and last take. Keep FIFO worker assignment, including any time
waiting for an available worker. Compare the following policies.

* **Wake** hands off every job and can observe a refund at insertion.
* **Take** hands off every job and observes after blocking only at take.
* **Local** if the next admission check would block just after issue
  and this job has at most 1,024 symbols, decode it nonpreemptively at
  the scanner for the same demand, without a worker. No worker signals.
  Recheck after completion or a take. The last job has the same rule.
* **Both** makes the same local choice but keeps worker signals when asleep.

In all cases the refund relies on actual output length. Never use a
predicted size to issue early. Ignore input stalls, lock costs, spurious
wakeups and effects on the demand of other jobs. Simulate 6–8 workers
and 6–10 permissions. With seven workers also double and quadruple
the demand paid locally, holding worker prices fixed. No extrapolation
to other workloads. Report take dates, local counts, waiting for
workers and both timing contrasts. Cross-check every schedule using
explicit occupancy and a separately derived release-date recurrence.
Reproduce Wake and Take at eight by eight, and every local finish
difference published by II there. Stop for any mismatch.

Primary screen at **seven workers and eight permissions**. Is the
delivery penalty of dispensing with worker observation by doing short
jobs here below the earlier 5 ms per ×4 scale? Qualify for a separate
physical comparison only if Local minus Wake is below 5 ms *and*
Take minus Local reaches 5 ms in at least three of the four traces
of **each** of C8 and C32. Report failures as well as wins. Contested
worker service is a distinct mechanism only if some FIFO wait is
positive. The other settings diagnose it, never replace the primary.
No i9 claim from changing service sites on prices measured at eight.
