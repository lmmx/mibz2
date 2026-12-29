# Recovered experiments and their scope

[history.tsv](history.tsv) identifies each of 52 source records by
branch, **commit, blob and path**. The date or branch tip alone is
insufficient. Use `python3 recover.py` to verify them or
`python3 recover.py --extract /tmp/output-history` to make a new
research copy by topic. The script reads local objects only.
In a clone missing the side histories, the following command fetches
the recorded branches without checking them out.

```sh
git fetch origin $(awk -F '\t' 'NR>1 && $2!="master" {print $2}' history.tsv | sort -u)
```

The checkpoint [RULE.md](RULE.md) records the decision before prototypes.
[RECOVERY.md](RECOVERY.md) gives the first oracle and additional scheduling
costs. Earlier times below belong to the listed regimes. No comparison
here prices a candidate by decoding into a result supplied by the caller.

## Four lessons for the proposal

**1. Reservation, initializing storage, writing output, and destruction
have different costs.** On the old i9, the 0.5.35 matched case measured
137.9 ms fresh and 123.4 ms with memory retained. The difference mixes
first writes, cache state and page acquisition. The 38–45 ms to give
back the result was outside the public call. The much larger ~70 ms
matched gap was on a VM. The cgroup, allocator and machine matter.

The recovered [pay-once ledger](https://github.com/lmmx/mibz2/blob/368967391cd6cbada2232c94e2507685e1a77737/research/composition-probes/fresh-output-pay-once/LEDGER.md)
covers the output and scratch. BOUNDS.md supersedes its own early
forecasts. On normal anonymous memory a fresh page must be cleared by
the time the process can read it. Even a copy by the kernel can pay
initialization under the relevant Linux configuration. The i9 boot
configuration and the price of clearing 2 MiB were unknown there.
Do not add a standalone clear benchmark to placement or treat the
10–20 ms estimate as a ceiling. The current code already obtains fully
initialized memory lazily where the allocator permits it. Calling
resize on another uninitialized result would add work or require a
different safety argument.

**2. A streaming helper and the whole-block route are different tests.**
The December 13 helper rescue with 1 MiB pieces was a real STOP under
its original rule even with x1 wall 0.818. Process CPU was 1.0285
[1.021, 1.036], past 1.02. The separate owner-directed production
comparison later weighed the memory cost and accepted the streaming
helper. The ten-worker direct route bypasses that assembly. Those gains
cannot be applied again on this route.

|operation|evidence|decision retained|
|---|---|---|
|Parallel prefault, upfront fill|VM helper x4 ratios 1.013/1.227 and 1.161/1.214 across layouts. Upfront spent ~30k extra pages and +117.6 MiB peak. One helper aborted under 384 MiB address cap.|STOP|
|Worker asks for blocks|i9 16 pairs. x4 1.0373, distinct 1.0289 even though system CPU fell.|STOP|
|Worker asks for 128 KiB|i9 12 pairs. x4 0.9911 unresolved, distinct 1.0103 [1.0012, 1.0194].|STOP|
|Paced contention|At ten i9 workers the registered excess was -0.5 ms. Alternative subtraction gives 2.4–3.2 ms, separate mappings recovered only 0.8 ms.|STOP for contention as a large target|
|Non-temporal copy via a 64 KiB hot tile|VM x4 1.1020/1.1523 fresh and distinct 1.0533/1.0246. Exactness did not pay the extra pass.|STOP|
|Install pages from finished tiles|VM userfaultfd installation 0.953/1.007 and settling first 0.933/0.933 missed their gate.|STOP|

Sources at cb1d3f1be include frontier/dead-ends.tsv, the three
prefault/first-touch deltas from December 13–14, the December 22–23
journals, and the contended-first-touch score. The case with unpaced
fresh writes **faster** than populated writes is a warning against
attributing all elapsed difference to kernel faults.

**3. Fewer faults alone can lose.** Unconditional interior huge-page
advice on fixed-capacity fresh storage removed 96.4% of VM faults but
took 1.954/1.625 times as long in the API. The earlier 0.5.29 physical
plan was withdrawn on route drift. The 0.5.33 direct registration
(#3703) was reviewed and unrun in the follow-up record. Neither is a
negative i9 result. The subsequent single-owner 2 MiB design got the
fault count down to 418–421. R/G looked good on the ordinary VM but
fragmentation cost 1.159. A paid 1.023 under fragmentation but its
guard misfired on 59/64 calls, and A/P 0.944/0.987 missed. The
[December 24 owner STOP](../../../frontier/deltas/2026-12-24-owned-huge-first-touch.md)
rules out an i9 retry of that design. No page-size request in this work.

**4. Keep ordering and scratch representation fixed.** The pay-once
replay found FIFO level on the real file. The saving from preferring
another plan until five finishes waited changed sign with block order.
The v1/v2 stage pools changed modeled lines. For example the v2 QLRU
replay gave 14,047 to 8,914 lines on file order. This is a model result.
The [stage-order decision](https://github.com/lmmx/mibz2/blob/a7e2fee26f05bdcc9adce3060779d58c07801a04/research/explorations/paid-inversion-climb/DECISION.md)
closed OM1 and E1. OM2's late buffer was small and unchecked. In the
[plan/finish split](https://github.com/lmmx/mibz2/blob/0d055ac5798d815749a3bc34a2e9dde37f2a84e8/frontier/deltas/2026-12-26-direct-plan-finish-split.md),
barriers cost 37–40 ms and two phases cost +77,868 faults on the VM.
Fixed 6+4 and 7+3 splits mismatched. The later SMT attempt lost on
distinct and pattern peak and stayed parked. Flushing completed tiles
cost 1.065 [1.035, 1.097] on the VM. Scratch overlay R at 86c7749e1
showed 0.981 on x4 but 0.995 [0.980, 1.009] distinct, missing its
two-input rule. No BWT, frame sizing, frame-demand, eviction, staging
or worker-order change belongs in this proposal.

## Closest counterexamples

The [A2 physical readback](../../../frontier/deltas/2026-12-26-ten-worker-memory-traffic-readback.md)
found 133.65 MB less tape fill, +160 MB **difference of median reads**
(1.414 to 1.574 GB), +151 MB paired **total** traffic and x4 ratios
1.0044/1.0042. The pay-once TRAFFIC.md paired estimate for **reads**
was +172 MB [154, 190]. The estimates differ by statistic. A large
contiguous fill may obtain ownership cheaply. Removing it can expose
later reads. The causal explanation was unresolved. A2 stays stopped.

Conversely the [separate frame-pool experiment](../../../frontier/deltas/2026-12-27-frame-pool-readback.md)
measured -9.43 ms on x4 but lost two small guards. It returned
LAZY_PAGES. Its comparator #3987 saved 2.75 ms despite +73 MB reads.
This did not reauthorize the original parked #3987 proposal. A reduction
in reads is a conservative screening requirement for our handoff, not a
universal law. We release a complete short payload by value and return
its prior storage to the existing queue. We don't give the page tape a
separate owner, add a heap allocation for each tiny job, or borrow any
frame-pool implementation. The other candidate changes only the first
reservation in two bounded growth cases.
