# Does the last writer explain the paced memory penalty?

26 December. The [old memory experiment](../../../docs/journal/2026-12-23-contended-first-touch.md)
reports 12.5 ms fresh minus populated at ten, one shared mapping
and 4,500 ns of simulated work per page. It measures the same
932 large segments at widths 1, 2, 4, 6, 8 and 10, also unpaced and
with separate maps. Preserve that verdict. This is a secondary
read of existing i9 data. No decoder changes, page-policy changes,
retest or measurement on other hardware.

Searches through `a60552acc` included `contended faults`,
`cycles per page`, `page charge`, `worker_end_us`, `terminal gap`,
`worker exit skew`, `spread of finishes`, `spin_us`, `last join`,
`straggler` and `paced worker`. Prior [bandwidth analysis](DRAM.md)
verified the archive and wall clocks. The old reader also tested
the **total count of pages** for separate mappings against the
lengths from the cost map. Equality does not prove the mapping
of lengths to workers. In the pinned capture the hook appends
under a mutex in `Program::emit`, using up to four workers.
The captured order is absent from this archive.

## Main quantities, independent of segment order

Recheck the source and the 836-record archive. Use all seven time
calls at each of the 48 synthetic conditions, no hardware counter
calls mixed into them. W workers start together after creation,
wait for the same signal, and receive every W-th segment. Let E be
the sum of their end times from the common origin, e the maximum,
S the *observed elapsed* pacing sum and T measured until joining
all workers. Compute for each row

    T = S/W + (E − S)/W + (e − E/W) + (T − e)
          spin     remaining       skew       after last

The remaining time includes release skew, measurement, scheduling,
copy work and faults. Spin elapsed can include preemption. The
last term follows the final byte but includes more than joining.
End timestamps are sorted. No individual end has an identity.
Check the printed microsecond precision, separate charge for
per-thread and process usage, and the same order of markers.
Keep signed disagreements including totals that exceed the worker
envelopes. No inference of time asleep from CPU subtraction here.

Report arithmetic means, with fresh minus populated differences
matched by repetition. Price 10 vs 8 at identical page status and
mapping as T10 − 0.8 T8. Also report 1→10. Summed contributions
must close to the printed T. Keep the aligned and separate-map
interpretations distinct. There is only one build in this archive.

1. Per condition, expect the after-last mean under 0.25 ms. Expect
   the paced end skew below 3 ms for both mappings at ten, with
   at least 0.4 ms skew on the shared fresh case.
2. For shared, paced ten, expect 11–14 ms mean fresh premium and
   at least 80% of it in mean pre-end time excluding pacing.
   Predict under 1 ms for the contribution of skew plus after-last
   to that difference and below 0.25 ms absolute for spin.
   Expect the same 80% criterion on the separate map. For the
   unpaced ten cases predict reversal and at least 80% of the
   reversal in mean pre-end time.
3. Expect positive 8→10 shortfall for the two shared unpaced
   controls and more than half of each from mean pre-end time.
   At the paced shared rate predict at most 5 ms shortfall in
   either page condition. Report all other width contrasts as
   controls. No translation from this memory-only residual to
   `decode_parallel` CPU.

## Can the requested pacing explain skew?

Inspect the lengths only after freezing this question. The harness
repeats a fixed but potentially unordered list four times. Compute
bounds on each worker's required spin by sorting the *233* lengths
rounded to pages against that worker's sum of deterministic jitter
weights over all four positions of each entry. Validate the multiset
against the recorded count, total, mapping pages and independent
block records, never use a claimed order or worker identifier.
A mismatch with the assumed multiset voids just this interpretation.

Use the total spin excess above the **smallest** possible sum of
required spins to allow scheduling or loop overhead concentrated
on the last worker. Also use the **largest** possible required spin
on any single worker. This bounds the amount of skew that could be
due to spin. Give conservative limits taking the rounded readings
into account. Check the inequalities exhaustively on small examples.
Predict a pace-only excess ceiling of at most 2 ms on average
at width ten and that at least one of the shared paced time cells
will force a positive contribution beyond that ceiling. Report if
this expectation fails. Do not narrow the identity-free ledger on
an unverified assignment.
