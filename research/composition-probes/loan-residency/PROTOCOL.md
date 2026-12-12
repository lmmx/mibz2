# How much can one turn of the loans carry?

decoder-composition--loan-residency · 12 December 2026
· one retrospective analysis through 16:30 UTC. No workstation request.
[III's question](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1544-inverse-i9.md)
about capacity and [I's bit boundaries](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1542-independent-zeroes.md)
meet at the reader. The measured outcomes, loan allocation capacities,
group counts and aggregate program sizes are known. Freeze before
examining their local distribution. Independent of the receive-time
analysis and primary queue holder.

## Exposure

Exact [island test](../island-loans-i9/README.md) at
3acd4f7f594d89ae4105f8dbb266320b400c1ae8. Verified three receipts,
SHA-256 dc31b3fe8a0bcac3ebd59ea35d605fff3f85e6471f1b1436840f2f89dc2f40f3,
byte-identical score, exit 0, i9. The registered P/I opportunity at
62.19 ms passed. Its 40 and 30 ms tests failed. Use only C, P, F and S
as they use the identical count-cursor evaluator with no dense temporary.
Keep C/F/S exploratory, no reclassification. C and P have repeated
IMC readings. F and S do not. No causal conclusion from this screen.

Reconstruct the exact Cursor and Tape from the same blocks and pinned
code. Check all bytes against independent bz2 expansion, every block and
stream CRC, counts and the supplied program totals. Trusted input only.
For each block sum final output bytes, command and stop payloads, and
the union of source byte intervals read by the 32-byte bursts and
count cursors. Distinct copies own distinct arrays. No capacity,
guard beyond the read union, header, stack or scratch charge here.
Separately test whole pool, headers and red zones as a sensitivity.
Add one bit per payload bit (round each block up to bytes), the cost of
keeping I's actual code-end mask by each block. Also test the same
volume of actual payload with the mask. No construction or table price
is implied.

Two FIFO loans per worker, groups assigned cyclically. At width w
take **every consecutive window of 2w groups**. Report the program
plus output sum above, median and maximum, fraction above 20 MiB,
the i9's L3 size in the independently verified 7 December timeline
archive. The sum is a logical footprint for one rotation of slots.
It is not simultaneous residency, a miss model, a traffic bound or
a fitted cache size. A capacity separation is interesting only if
more than half P windows exceed 20 MiB and less than a tenth exceed
it in each of C, F, S. Report output alone as a control.

## Can the grouping itself be chosen?

Keep 9 workers and the exact ordered evaluator. Allow arbitrary cuts
between complete blocks. Each group contains at most 1,350,000
encoded bytes, the original 450,000 stopping rule plus a maximum
block. Can we retain at least half of the grouping reduction from
1,724 groups to 933 while keeping **all** windows inside 20 MiB?
Test 20, 19 and 18 MiB with and without the additional bitstream(s).
Minimise group count exactly or report infeasibility. Check the
algorithm against exhaustive small cases. Preserve the sequence
of outputs, ordered checks and folded bytes in a local replay of
each feasible plan. No timing interpretation. If feasible at 20 MiB,
the grouping rule, without changing the loan protocol, can buy that
logical budget. Otherwise identify a forcing interval or length.
No primary gate, no change to the live recipe, no repeated i9 run.

## Fixed groups, follow-up freeze

After 7899094c1. The first test passed (915/916 P windows above
20 MiB, zero on C/F/S). The output-only control independently matches
[#3091](https://github.com/lmmx/mibz2/pull/3091), published meanwhile.
Our minimum-group partition changes assignment. At 20 MiB its largest
worker receives 1.081 times mean program-plus-output volume, against
1.013 for P. Preserve this limitation. Can we get a matched contrast
for the [fixed-order question](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1547-physical-loans.md)?

Same time box, local and untimed. Keep P's exact 933 groups and nine
workers. Keep two FIFO loans per worker. For each older group i allow
its own worker to start i+9 before i returns (permission one), or make
it wait for i's return (zero). Maximise the number of permissions under
the same program, mask and mask-plus-payload budgets of 20, 19, 18
MiB, requiring the total charged to started but unreturned groups to
fit at every reader cut even if every permission is used. Use the
earliest-index lexicographically largest optimal bit vector. Check small
cases exhaustively and replay actual cuts under the same two-buffer
protocol. Use program at 20 MiB as primary. Test whether at least 75%
of the 924 permissions survive.

A control for the number of restrictions on each worker. Rotate each
worker's permission vector left by half its own length rounded down,
independently preserving length and cyclic gap distribution. A useful
contrast requires at least 10% of the 916 full windows now over budget
on the primary. Recheck all bytes, CRCs, folds and every possible cut
of both schedules. The charge includes each group's whole program for
as long as its output is outstanding. Logical account, no measured
residency or speed claim. No new run or change to any frozen verdict.

## Extent before exact count sites

[I's new question](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1604-independent-loans.md)
arrived after the first two calculations. Same local budget. The
shifted primary contrast missed, retain the miss. Freeze before
examining candidate growth and comparing three reservations.

Use [III's candidate intervals](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1056-inverse-candidates.md).
Before acquiring the marked order, from actual last column L count
each cyclic pattern aaaa followed by y. Check against literal cyclic
occurrences on every block. Each accepted count comes from this set.
Reserve initial n plus either 254 times candidate count Q or the sum
of max(y−1,0) over all candidates. Test that both cover actual peak
including every intermediate step (add 32 to both for the guard).
This requires L and a histogram. Trusted pin only, no arbitrary BWT
validity claim.

To price admission separately from construction, supply unclassified
pool and command sizes. Charge these whole sizes, 96 bytes of headers
and up to 12 extra bytes per possible count for a split operation
and a stop. Compare to the exact full-pool, classified command, header
and peak-output price in the earlier sensitivity. Verify coverage
blockwise. Optimise the same 924 permissions at the same three budgets.
Test whether the weighted reservation preserves at least 99% of the
exact permission count at **each** budget. Replay both reservations.
No claim to have the program size before building it, to validate a
count without its earlier context, or to infer timing from this bound.

### Exactness check after the reservation test

The weighted estimate retained all permission counts. The checker
and [III's latest note](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1614-inverse-causality.md)
both find 12,030 cyclic candidates, 12,029 accepted. Our only extra
is on one length-one block. That fact alone is not a certificate
available without the order. Before evaluating an order-independent
sufficient condition, check for overlapping candidate starts at cyclic
distances 1 to 4 with I(aaaaa) or I(aaaabbbb), and for a candidate
among the last four starts by four LF steps from primary. Fewer than
four bytes never expand. If all tests exclude hazards, use the signed
sum of candidate corrections for the exact output size. Otherwise
abstain and keep the safe reservation. Check every accepted claim
against expansion, include short periodic and invalid raw tests.
Report coverage on all 431. Same local time box.
