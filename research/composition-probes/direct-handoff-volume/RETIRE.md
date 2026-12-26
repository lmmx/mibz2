# The two starts per worker in a fresh call

**T removes nine thread launches on each direct case.** The output
still shrinks in place. On ×4 the caller still releases 52.89–56.31 MB
of address ranges after the shrink and before opening the verification
file. Much of that range could be sparsely backed. No wall measurement.

[Forecast](RETIRE-RULE.md) · [Reproduce](retire/README.md) ·
[20 observations](retire/all.txt). One process each, the public
control and T from the two locked release layouts. The Linux tracer
counted successful starts and exits, without timings. Every launched
thread registered its robust list and rseq. All 20 outputs passed the
full byte check and all threads exited successfully. No clone attempt
failed. Launch counts are totals across the call, excluding the caller.

| Input | Request | Route on fixture | Starts, control | Starts, T |
|---|---:|---|---:|---:|
| ×4 | 1 | Shaped | 11 | 11 |
| ×4 | 8 | Shaped | 18 | 18 |
| ×4 | 10 | Direct | 18 | 9 |
| ×4 | 20 | Direct | 18 | 9 |
| Held 256 | 10 | Direct | 18 | 9 |

The [shaped call](../../../src/lib.rs#L1282-L1308) has a feeder,
scanner and stream workers plus successive waves of output copiers.
The first ×4 reservation is 4 × 47,419,732 bytes. Three doublings of
that reservation are needed. [Assembly](../../../src/whole.rs#L51-L79)
chooses copiers by `available_parallelism`. The observed totals fit
two per epoch on this host, one feeder, one scanner and one or eight
workers. The same request need not pick this copier count on the i9.
The two groups of 18 launches need different explanations. These
counts cannot be used as the divisor for worker time. Compare the
[forced widths](T-CHECKS.md) separately.

## What changed at direct admission?

All 12 traces have nine starts before reserving output. All nine
workers entered `exit` before reservation in the control and zero
did in T. In the latter all survive through the handoff. All worker
exit entries in both roles precede shrink on this host. Tracing
changes scheduling. Neither the `exit` entry nor a post-return file
open locates the last tick charged to the process. Keep the
[uncertainty in the i9 ledger](EXIT.md).

**Miss on every pair.** The control had exactly nine more `MAP_STACK`
mappings. The forecast was fewer than nine. Following the actual
stack addresses in `clone3` shows the control reused all nine regular
stacks. Each thread separately installed a signal stack from one
more mapping. Including those small mappings the control has 27 and
T has 18. Any per-start model that charged for a new resident
full-size stack on all 18 starts would be overstated.

## What remains at the end?

| Input | Requested bytes | Mapped | In place after resize | Caller unmaps after resize | Released address span |
|---|---:|---:|---:|---:|---:|
| ×4 | 962,315,200 | 962,318,336 | 838,803,456 | 53–57 | 52.89–56.31 MB |
| Held 256 | 217,111,104 | 217,112,576 | 186,302,464 | 58–66 | 80.55–90.96 MB |

Every direct call had one initial mapping and one same-address
`mremap` for the destination. No advice there, no replacement, and
the release of the returned vector followed opening the reference.
The table excludes this last unmap. Both predeclared caller cleanup
thresholds held on every direct observation. On both the original
[source](../../../src/placed/contiguous/budget.rs#L119-L154)
and [T](team/t.patch), the successful single-epoch path drops
`carry`, truncates and shrinks the destination, and only then drops
the decoder scratch. The table identifies an interval. It cannot
assign every call to a particular vector.

Next separate the [pages resident in those ranges](RESIDENT-RULE.md)
from unbacked address space. No change to the hypothesis or the
workstation priority.
