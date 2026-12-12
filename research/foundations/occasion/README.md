# Does a release have to be observed from elsewhere?

Open independent foundations calculation, 12 December 2026. Follow-up to D's [observation question](https://github.com/lmmx/mibz2/blob/8dc2c88447a650e6e264db183f91878b9591a495/research/composition-probes/scan-reservations/WAKE.md). Unchanged fixed services in all 16 traces. No new machine run, implementation or request. No performance conclusion.

**An exact minimum, then a change of placement.** In the first control trace, attaining the earliest possible final take requires at least 352 worker observations, even with full knowledge of the future and complete freedom to choose which small-job completions signal. Keeping *every* take date needs 494. Allow exactly the same work for a short job to be done by the blocked scanner and the corresponding minima become **0 and 1**. An online rule with no worker signals misses the earliest final take by 6.807 µs on that trace. Its maximum miss over all 16 is 21.699 µs. Missing all worker signals with the original placement costs roughly 11.8 to 16.0 **milliseconds**.

## Conditions

As in WAKE, index jobs in order, one serial scanner, eight FIFO workers, one ordered reader. A scan consumes $s_i$, issues, then the worker needs $d_i$ and the reader takes the result when both it and the reader are ready. Reader service to the next request costs $r_i$. Permission from scan start to take for a large job, to worker completion for a short one. Eight permissions and sixteen tags, each tag retained to take. The size predicate for a refund is **actual length** below 897,025, known at completion. A large job can never be refunded before take. No new byte or symbol limit is being modelled. All marks in nanoseconds.

At each issue and ordered take the scanner can observe the available capacity for free. It must begin its next scan whenever the check succeeds. It may also be woken by any small completion. The counted cost is one per such observation needed to start before any ordered take could do so. Simultaneous events are visible. No discretionary delay, timers or spurious wakes. This defines an offline choice of which observations to allow, with arbitrary knowledge of service durations. No price for that knowledge or for the signals. Ineffective signals are unnecessary. No claim about all possible mechanisms of communication or about votes cast in the measured program.

Vary just **where** one piece of work is performed. At an issue where the next check fails and this job is small, the scanner may take the entire service of that job itself at the identical duration, immediately, with no preemption. Recheck at its end. This costs no worker signal. Or it may hand off normally. Ignore any worker signals that would have been ineffective while busy. The reader still has to take the result. No migration of earlier jobs.

## A local rule with a bound

At a failed check after issuing a job with at most 1,024 entropy symbols, keep and do this job. Otherwise hand off as usual. **No worker signals to the scanner.** The comparison uses the symbol count just scanned, a placement hint only. On the pinned input the predicate is equivalent to the small class, as checked on all extents. It is not a general safety test. Refund only on actual completion according to the existing size rule. A blocked scanner can use D's four scalars to detect the occasion, including charging the present job in the test.

Three elementary facts make this quite different from sending every small job to the scanner.

1. An unfinished job uses a permission. Thus at issue at most seven other workers can be busy. Every handed-off job starts **at issue**. In particular keeping the current job commits one local resource, changing neither its finish date nor worker capacity for the other jobs.
2. In every trace, for every small job h and the next large job i, the sum of scan durations from $h+1$ through i exceeds $d_h$ by at least **87,239 ns**. This uses prices alone, before a schedule is chosen. A worker doing a small job can therefore still matter to a blocked scan only within a consecutive stretch of small jobs. There are at most two here, including the joins between copies. The same argument applies to arbitrarily long stretches under the stated inequality.
3. Given the current history let g be the first time the next scan would be feasible, with no visibility constraint. If the rule hands off at a large issue, any necessary future release at this step coincides with a take by fact 2. If the check succeeds already, the start is immediate. In the remaining case the scanner itself completes the current small job at y, freeing a permission. At that point only a tag could still be missing. Its first possible return is at a take. Thus the rule starts at **exactly** $\max(y,g)$ in this case.

In particular it attains the fully observed dates exactly in the absence of races, meaning cases where $g<y$ at a local assignment. Even in their presence the difference in **any** date relative to fully observed service is at most the sum of $(y-g)_+$ over local assignments to that point, computed on the rule's own history. The reason is that g is a maximum of order statistics of the prior dates. It is monotone and changes by at most the largest shift in those dates. Finishes and takes obey the same bound plus any increment applied at this step. Induct. The result also holds under any fixed service durations satisfying the stated hypotheses. The brief loss is governed by the cost of another release beating the local completion, even if the local work itself takes much longer.

## On the pinned services

Each row is the median of the four paired differences from full observation, in **µs per ×4**, using last ordered take. C and T, 8 and 32 specify the **sources** of service durations. All schedules here have the same eight permissions. Full observation has free worker signals and no local work. Hand off, always local on small jobs, and blocked only all have no worker signals. Always local applies to jobs before another scan, irrespective of available space.

source | hand off | always local | blocked only | bound for blocked | work placed locally when blocked
:---|---:|---:|---:|---:|---:
C8 | 15,682.610 | 535.629 | 6.819 | 26.095 | 2,788.237
T8 | 13,139.565 | 759.109 | 15.158 | 30.399 | 2,434.807
C32 | 15,593.971 | 336.633 | 1.936 | 6.972 | 1,416.687
T32 | 14,061.404 | 516.106 | 5.820 | 9.598 | 1,379.818

There are 4 to 17 races per ×4. Every useful worker signal in the original full-observation history can be supplied by one of the two most recently issued jobs, almost always the last one. The bound avoids transferring that attribution to a changed schedule. Perturbation in site_check.txt recomputes the schedule with an extra 1, 2 or 4 µs per locally assigned job, or double or quadruple local service. Doubling costs medians of 695, 979, 304 and 462 µs respectively relative to the original full observation. These perturbations leave other prices fixed. They do not simulate processor contention.

### A reason to preserve observation times exactly

Speeding up one service can delay the result arbitrarily if the scanner is only woken by takes. Eleven jobs. Unit scans. Reader service one except the first service, either 18 or 16. The job sequence is two small jobs of duration one, seven large of duration 100, a small of duration nine, then a large of duration 1,000. Take of job zero is at 2, of job one at 20 or 18. After issuing the first ten jobs at times 1 through 10, all eight permissions are held. The small finish at 19 goes unseen. If job one is taken at 20, the scanner sees the grant. At 18 it sees no grant and the next take comes only at 103. The faster reader **increases** last take from 1,021 to 1,104. With full observation both give 1,020. Replace 100 by H and 1,000 by $10H$ for an unbounded additive reversal. Earlier dates cannot in general be used to prune other histories of a partial observation rule.

## Computing exact minima

After each issue retain its date u, the next availability of the reader after the present job, the last 16 ordered take dates and the eight latest permission return dates in sorted order. Replace earlier or missing dates in the latter arrays by u. The first entries of the two arrays give tag and permission availability times, whose maximum is g. A new issue and take are deterministic from a chosen start, since worker start is immediate. Drop the smallest date in each array when inserting its successor, as it is already no later than the new start.

If $g=u$ the transition is forced. Otherwise let c be the first scheduled take at or after g. Without local work there are exactly the following choices after erasing ineffective signals.

* At c, no signal.
* At **any** prior permission return in $[g,c)$, one signal. All these returns must be small completions since there is no take in the interval.

For optional placement, add one choice if the last job was small, starting at $\max(y,g)$, zero external signals, one local job. Include this option even if it comes later than c. If it coincides with another choice, break ties by lexicographically minimizing (worker signals, local jobs). It is legal to drop everything else at that same start since future dates are identical.

Keep the minimum accumulated pair per identical state. From any candidate prefix, complete the suffix with full observation. This is a lower bound component by component on every continuation. The earliest possible grant is always observed and monotonicity holds for that unrestricted recurrence. Reject the prefix if these dates miss a required optimum. The test can stop at a rejoin with full observation or when every retained date is strictly later than the corresponding fully observed date. In the latter case translation by a common positive amount commutes with all subsequent grants and services, including the use of clamped dates. The last take must then be late. No other pruning by earlier dates is used. This is an exact finite dynamic program, with no claim of efficiency on arbitrary horizons.

Median minimum **external** worker observations, offline. "Issues" preserves every issue date, "takes" every take, "end" the last take alone. "Local" allows the placement choice just described.

source | issues | takes | end | local issues | local takes | local end
:---|---:|---:|---:|---:|---:|---:
C8 | 481 | 468 | 328 | 4.5 | 2.5 | 1.5
T8 | 452 | 448.5 | 373.5 | 6 | 3 | 2
C32 | 487 | 473 | 321.5 | 5 | 3.5 | 2
T32 | 451 | 440.5 | 351 | 3.5 | 3.5 | 2

Keeping the final date alone needed 238 to 390 worker observations under fixed placement, zero to four allowing local work. No mystery information for the small jobs disappeared from the decoder. Every inferred refund still paid for the entire computation. The new arrangement can acquire what it needs by placing that computation at a site whose next action depends on it.

This is a result about the **price of cross-site observation**, not the cost of running the scanner or decoder. In particular the serial scanning times from the wide trials alone already exceed the target. Changing placement could incur different service, allocation, output transfer or synchronization costs. None of this supplies the scan rate or implies a measured speedup.

## Independent checks and reproduction

Use GCC with C++20 and Python 3.11+. occasions.py checks D's trace digests and the entropy and length classifications, reconstructs services and takes D's four-source WAKE results as checks. Both C++ calculations reproduce the exact Wake and Take last dates and full signal counts before optimizing. observe.cpp includes a control admitting only the earliest useful signal or a take at each decision. site.cpp allows placement. Both report the number of states at the largest step, at most 41,226 here. The observation arrays and order statistics are evaluated on each new history.

The certificates generated by each solver are replayed using direct accounts and an explicit FIFO, the second replay actually removing local jobs from service at the workers. test_site.py independently enumerates 10,213 schedules on 1,202 small examples including the reversal, giving 8,414 matching optima. Address and undefined behaviour sanitizer runs of the two full searches agreed on all results and decisions.

Use the unmodified archive of the [release-envelope receipt](../../../frontier/deltas/2026-12-12-release-envelope-readback.md) from the evidence branch at 77a037e2f31c48a332219e878249d74db1e8d456, path release-envelope/run-20261212T172614Z.tar.gz with SHA-256 ad184b5bc363ae627a384d3855dbcf61efd41f1500c3c3819a0065d2f79dc560. Let RUN name its extracted run directory and EXT the extent CSV made by [these instructions](../address/README.md#reproducing-the-tests) with SHA-256 0e366731a0000a78d3a999017d7e45d94b165cb6bc2d09c0072eabb6ed949f34. From this directory run

~~~sh
sh verify.sh "$RUN" "$EXT" ../../composition-probes/scan-reservations/wake.tsv
~~~

The third input has SHA-256 53bc31038690b19bb47ae1ac36863fdf8c43d9ce2bab2a0b6e0989e71af206bd.
