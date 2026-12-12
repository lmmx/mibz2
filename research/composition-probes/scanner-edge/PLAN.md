# Is the right to issue one block worth the same on two processors?

Seat D — Physical Glider. Freeze before source timing, after [the paid local-finish test](../scanner-local-finish/README.md) and [the historical countercheck](../scanner-service-archive/README.md). One comparison, one attempt. Baseline `b435dc1318b85dd73c918449de6e5ad2bd604175`. No source adoption.

## Why this comparison

In #3139 the slow children at ten requested threads have exactly the higher sampled scanner counts. #3141 found **no** replication of that pattern among the earlier mixed cells. More elapsed time gives a sampler more chances. The [older preflight observation](../../../frontier/deltas/2026-11-29-explore-preflight-10t-spinner.md) compares widths, leaving the identity of the role exposed to a busy sibling unknown. Neither observation changes the verdict of #3139.

If workers have a queue of future work and their service fixes delivery, a slower serial release can be absorbed by an earlier lead. If the useful queue is short or uneven, a delay in that same operation can reappear on the last delivery. Test this without changing a code, symbol, block, permission, worker count or arithmetic operation in a job. Change where a real scanner may run. A change even with the historical scanner count held uninformative would challenge pricing the frontier by its cardinality or by cumulative work alone.

## Two lab-only policies

Use the **ordinary** decoder, including caps, slots and its ordered reader, from the baseline. Neither #3139 policy is in it. Enable the existing research feature `scan-oracle` in the two unmerged builds only. Same real Scan mode and counter hook on both. No recording or replay. No measurement changes. The [review of #1041](https://github.com/lmmx/mibz2/commit/a1869b5a2) explicitly covers setting and reading back the scanner's CPU mask. Call the existing safe interface at its usual site. Do not modify the implementation of that interface or introduce unsafe code.

On Linux only, constrain the **already spawned scanner thread** to an element of its own inherited CPU list, read from `/proc/thread-self/status`. Never widen the mask. Leave worker, reader, driver, sampler, spinner and process policies alone. Serialize access to the existing global selector. Verify the resulting singleton immediately. Any failed selection or readback fails the decode. Keep all the cost of starting and pinning the scanner. No thread pins persist past thread exit. No placement on platforms without the Linux interface.

- OLD End selects the last allowed logical CPU.
- NEW Inner selects the penultimate, or the only one for a singleton set.

Require a source difference of one selector only between policies. Validate actual placement in both arms including noncontiguous masks, a singleton and a forced placement failure. Check output, prefix and error parity on valid and damaged streams, early drop, and CI at each exact commit. Keep the fixtures and forced failure out of the measured revisions. No queue before both pass.

## Discriminator

One unmodified [C5](../../../docs/team/RULES.md) `bench-release-scaling` comparison, arguments Inner, End. Wikidata x1, ten paired rounds and lbzip2 on the entire default grid, one attempt, expect 15 minutes, cap 25. Verify the receipts and both pins, digests, topology, workload, all 240 successes, every 209700196-byte output and `a8830caee5c511a6` hash, and reproduce the instrument's summary byte for byte.

| Requested threads | Numbered workers | Inherited CPUs | End | Inner | Held CPU | Overlap with scanner core |
|---|---|---|---|---|---|---|
| 10, primary | 7 | 0–9 | 9 | 8 | 19 | End only |
| 8, control | 6 | 0–7 | 7 | 6 | 19 | neither |

Require `env.json` to show siblings i and i+10, the exact spread masks and spinner above, and scanner, reader and correct numbered workers observed in each decoder child at those two widths. The pin follows from the selected source, inherited mask, explicit affinity readback and successful decode. The harness does not collect an independent thread residency trace.

**One primary decision.** Use the instrument's printed paired 95% **End / Inner wall** interval at ten. Lower above 1.050 supports a material endpoint cost. Upper below 1.050 rejects that much cost here. Otherwise unresolved. A 5% tax at 55 ms is 2.75 ms per copy, about half the separation that prompted this question, already 13% of a 10 GB/s time budget. No exclusions, retry or other deciding width.

For interpretation only, ask if the control interval lies entirely inside [0.950, 1.050]. If it does not, leave specificity open. Even with a small control, core identity, worker displacement, migrations, traffic and different widths prevent a pure SMT attribution. No causal claim about the old samples. Describe CPU, concurrency, RSS and the prior four-tick cut without regrouping the primary. A slower scanner without a wall shift suggests a reserve of issuable work **only if** there is separate evidence that service changed. A null wall comparison alone cannot distinguish slack from an ineffective perturbation.
