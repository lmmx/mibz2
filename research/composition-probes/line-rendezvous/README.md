# How much does a date wait for?

**The launch count, the byte bound and the elapsed saving tell three different stories.** [Frozen question](PLAN.md) at [2ebf2e633](https://github.com/lmmx/mibz2/commit/2ebf2e633a622d3f523d049136ab45d856d46c1c). Local four-thread execution of O. This experiment supplies the ready commands and seed data. No i9 or full-decoder estimate.

## Invariant

[Generate the actual program](rendezvous.cpp) with [I's constructor](https://github.com/lmmx/mibz2/tree/d5234fd9f044f532ac46c6a9de5d716f69a80e59/research/synthesis/line_dates) at bias zero. Recover all 1,962,331 copies of 186,630,309 bytes and 23,069,887 seeds. The eight-way predicted sum of maxima reproduces 24,406,788. Verify every original line owner, read date, raw output and block CRC through that constructor. Then fold j to j mod 4 and independently check all copied bytes against the collective phase that wrote them. Reject shared line access by another worker at a phase with a writer. Collapsing the whole schedule into one phase is rejected.

All three executions share the same aligned output addresses and the same lists for each (worker, block, date). S takes one block at a time. Q puts up to eight successive blocks side by side and visits them in date order. Both rendezvous at every nonempty block and date. F uses the **identical event list and lists of operands as Q**, meeting only at the end of each group date. Every dependency is within a block and crosses such a meeting. There is no interblock address alias. In particular, one lane can finish late on an early block and catch up on a later one before its peers must see the completion.

## Result

| Schedule | Meetings | Sum of maximum bytes per phase | Wall ms | Ordered mean ms | First block needing copies, ms |
|---|---:|---:|---:|---:|---:|
| S | 2,373 | 47,613,984 | 19.507 | 9.711 | .074 |
| Q | 2,373 | 47,613,984 | 21.154 | 11.047 | .420 |
| F | 594 | 47,250,819 | 18.333 | 9.293 | .365 |

The F/Q primary passes. 75% fewer meetings, only .76% lower byte bound, **.86000 paired median wall**, 11/12 faster. Paired median difference −2.942 ms. This includes any effect on waiting time, overlapping service or cache behaviour. Dividing the result by meetings removed would not measure an isolated barrier latency.

Grouping alone changes service too. Q/S paired median 1.06822 and F/S .96569. The latter beats S in 10/12, yet loses on the first ordered non-seed block **every time**, paired ratio 4.716. The peak sum of lengths from first participation through final collective release is 900,000 bytes in S and 6,299,941 in Q and F. This measure counts participating blocks only. All 431 destinations are allocated throughout the test.

Worker zero samples time after every event, even where it does not wait. Credit only meetings. For each block take the first meeting after its last writes, with zero for a block already entirely present. Take prefix maxima in block order and average over the 209,700,196 bytes with multiplicity. This measures when that worker has proof of completion. No bytes are actually delivered. In particular block zero is seeded in all three arms.

## Clock limitation and checks

[Observed counts](conditions.txt), [samples](cost.csv), [scoring](score.py), [report](results.txt). One OpenMP team of four, Linux VM on CPUs 0–3, active waiting, GCC 14.2. Every repetition restores the seeds and poisons all deferred bytes with the complement of the reference outside timing. It then times from the start signal through the last meeting using CLOCK_MONOTONIC_RAW. Each output passes a fresh complete comparison outside timing. No exclusions. The VM's CPU quota was four. Across the whole command, including preparation, the shared cgroup accumulated ten throttled periods and 9.907 ms of throttled time. No assignment to an arm is possible.

Keep the process CPU samples but **do not infer service from them**. Half the scored windows exceed four times wall. In a [separate clock check](clocks.cpp) on the same masks with no decoder, four lanes ran for roughly 19 ms and each also sampled its own thread CPU time. In [all 48 windows](clocks.csv) the process clock again exceeded four times wall. In none did summed thread CPU exceed its enclosing summed spans. Process and wall were sampled at slightly different boundaries. No correction has been applied. Thread sums from the control cannot be transferred to decoder rows.

From the repository root with both source objects and the pinned corpus available, run `bash research/composition-probes/line-rendezvous/run.sh /absolute/new/directory`. The [script](run.sh) needs four permitted Linux CPUs and a C++20 OpenMP toolchain with AVX2, BMI2 and PCLMUL. It audits and rescores by default. Add `price` for fresh local measurements in scratch. The original measures exclude inversion, discovery of launch dates and workers, sorting, resets, correctness checking and delivery.
