# A fast worker can be buying a later scan

[Prespecified test](PROTOCOL.md) at 75381f496. The real-scan 32-slot
test **missed**. At equal aggregate prices, closing the window from
unlimited to 32 raised the bound by 0.930 ms [0.674, 1.052], paired
median [positions 3,10]. The analogous 3.002 [2.186,4.214] rescales
a very small replay cost, outside the primary rule.

## Which joins matter?

Model an ideal scanner, eight identical workers, one ordered caller.
No shared-resource slowdown, startup, input delay or startup credit.
Let s, d, c be scanner, decode and caller service, A issue, T ordered
take, R reader free, w credits. Times before block zero are zero.

    A[i] = max(A[i-1], T[i-w]) + s[i]
    T[i] = max(R[i-1], A[i]+d[i], max_{j<=i}(A[j]+sum(d[j:i+1])/8))
    R[i] = T[i]+c[i]

These are lower bounds by induction. All jobs j through i must run
after issue j and finish by take i. Subtract the work prefix at j from
A[j] to maintain the inner maximum in one pass. A constructive upper
bound uses earliest free worker in issue order and feeds back its own
takes. A take releases credit *before* turnaround. For w ≤ 8 a worker
is always available on issue, so the single-job term and reader order
suffice. For wider windows the bounds can still coincide. Neither
schedule describes arbitrary real dispatch or a hardware limit.

Exploratory consequence of the registered grid, unchanged scanner
and reader prices, all decode spans reduced by 1/8. For each trace
subtract fast FIFO from original lower, and fast lower from original
FIFO. This sandwiches the change in optimum in this model.

| Observed scanner | Credits | Median original lower / FIFO ms | Median lower / upper on saving ms |
|---|---:|---:|---:|
| real | 8 | 182.96 / 182.96 | 13.524 / 13.524 |
| real | 16 | 146.73 / 146.73 | 0.495 / 0.495 |
| real | 32 | 146.10 / 146.10 | 0.073 / 0.073 |
| supplied | 32 | 76.17 / 77.51 | 7.400 / 10.053 |

At eight credits a delayed publication can stall another scan even
when other workers are free. This can magnify a change beyond total
worker saving divided by eight. Buying credits helps the *slower*
worker more. Giving up credits to show a larger effect makes the
system slower. The price of work should include which later scan it
can release. Even zero turnaround leaves the 8-credit real median
lower bound at 182.44 ms. Private prefix availability alone cannot
free the slot in this reader.

## Sources and reproduction

Verified started/evidence/ended receipt family
bench-oracle-crossing-timeline/20261207T090824Z-fa25974a0aa8, sidecar
and archive. The pinned timeline physical.py score reproduced score.json
and outcome.txt byte for byte. The [measured result](../oracle-crossing-composition/timeline/findings.tsv)
is unchanged. Both arms supply construction and order. These are different
jobs from the paid tour. In particular the 1/8 cut is hypothetical even
on ineligible jobs. Elapsed spans include stalls, and turnaround includes
reader overhead. The model freezes them, omits all handoff delays, and
does not measure DRAM or replay a rescheduled execution.

From this directory with the evidence commit fetched, run

    git show 944e912a2c9e17a8607faccdd9959d0f0e1b30a0:oracle-crossing-timeline/run-20261207T090829Z.tar.gz >/tmp/timeline.tgz
    python3 -B test_cuts.py
    python3 cuts.py /tmp/timeline.tgz >/tmp/grid.tsv
    cmp results.tsv /tmp/grid.tsv

1724 denotes unlimited. Each trace passed the prefix lower check at
actual prices. The uniform column replaces the scanner profile by its
balanced mean. Free deletes only reader turnaround.
