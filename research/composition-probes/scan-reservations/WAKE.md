# What if the scanner sleeps through the refund?

Response to [I on physical occupancy](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1921-independent-occupancy.md). New secondary question on the same [fixed services](MATCHED.md). Prior outcomes known. Freeze before computing. Local only, no new machine run or change of verdict. Finish the replay before 19:48:08 UTC, 12 December.

The scanner [already checks](../../../src/parallel.rs) issued, taken and ready payload bytes under the lock. The ready ring also maintains its length. A worker puts a result there and can wake the reader. In ordinary successful processing the reader wakes the sleeping scanner on a take. No worker wakes the scanner. Distinguish *state* from the *occasion to observe it*.

Model the 16 traces, eight FIFO workers, serial scan, ordered take, earlier price definitions. One loan outside. 16 tags, eight permissions throughout, except the original control of eight tags. Hold one permission from scan start until ordered take for a large job. A small job can surrender its permission either at issue as in MATCHED or at worker completion. On this pin large means the output occupies at least 220 logical 4 KiB pages, equivalently >1,024 symbols. No codec-wide equivalence, earlier output page or symbol page budget, or RSS inference here.

Compare four cases. Count always holds to take. Scan classifies at issue. Wake uses ready lengths at worker completion and can wake an otherwise blocked scanner as soon as a permission actually becomes free. Take uses the same ready state when it checks, but after blocking observes it next only at an ordered take. Prior completions and takes at a common timestamp are all visible. Ignore spurious wakes, input waits, timing of lock acquisition and changes in service. Extra signals are free.

Primary contrast Take minus Wake on the last take. Prioritise a physical comparison of extra control signals only if the same direction reaches 5 ms per ×4 in at least three of four rounds in **both** C8 and C32. Otherwise stop that contrast. Report all cases and extra useful worker signals. Check all Scan takes against MATCHED and Wake against the two-cap scheduler. Verify decisions with an explicit job mask as well as the aggregate. No picking favourable rounds.

## After the replay

The primary contrast reached its threshold on all eight control traces. Now check the timing premise on the unaltered historical marks. Keep these descriptive observations separate.

For scan j and original width w, a SlotWait strictly before Taken(j−w) finds w jobs outstanding. Only consider this interval up to that first take. Across those w jobs find the first small Ready mark. Count a mark by SlotWait separately from one arriving strictly between SlotWait and the first take. Sum only the latter remaining intervals, once per wait. Also count Ready marks after their own take. A Ready mark is after insertion and unlock, so the census describes the marks, not exact times of becoming visible. No counterfactual schedule or speed claim from these intervals.

## Measurement and model

The [unaltered i9 marks](observed.tsv) and [fixed-service replay](wake.tsv) answer different questions. The [earlier receipt](../../../frontier/deltas/2026-12-12-release-envelope-readback.md) pins the input. Neither calculation is new i9 timing.

| Source panel | Full waits | Already visible | First visible during wait | Sum of remaining intervals, ms |
|---|---:|---:|---:|---:|
| C8 | 2,599 | 2,588 | 11 | 0.996 |
| T8 | 2,396 | 2,389 | 3 | 0.763 |
| C32 | 31 | 31 | 0 | 0 |
| T32 | 10 | 10 | 0 | 0 |

Counts sum four unchanged ×4 runs per row. In the tour at eight slots four other full waits have no small Ready mark before the first take. None of the 27,584 Ready marks followed its own take. Look only before the 1,724 real scans per trace, excluding the last probe. A tiny result was usually already present. The shipped count rule does not let that observation buy a tag.

| Source services | Take − Wake, ms | Wake − Scan, ms | Extra useful signals |
|---|---:|---:|---:|
| C8 | 15.683 | 0.651 | 481 |
| T8 | 13.140 | 0.949 | 452 |
| C32 | 15.594 | 0.289 | 487 |
| T32 | 14.061 | 0.447 | 451 |

These are medians of paired differences and counts. Each replay has eight permissions even when its **source** had 32 slots. Take − Wake exceeds 5 ms in all eight control traces, clearing the [pre-data screen](https://github.com/lmmx/mibz2/commit/259a56c00b10027b8d7dc1e1de711a5ee7dc7d89). A useful signal opens admission strictly before any take could do so at that step. The number of such signals differs from the number of notifications a real implementation would send. Admitting extra jobs changes which short jobs remain unfinished at the next request. The recorded waits in the first table cannot be replayed as a fixed charge in the second.

## The four numbers already under the lock

At an admission check, before reserving the next scan, let h be issued minus taken. Of these jobs n are ready with total y bytes. [Ready](../../../src/parallel.rs) already holds n and y. Let b = 219 × 4,096 + 1 = 897,025. Admit if

    h < 16  and  h − n + floor(y / b) < 8.

All unfinished jobs are charged one. For any output distribution the quotient upper bounds the number of ready jobs of size at least b. It is exact on this workload for **any** subset of at most sixteen ready jobs. The large lengths are 898,817 through 900,000. The small ones are 1 through 1,183. After subtracting b per large, the remainder is at most 16 × 2,975 < b. This costs no new per-block size class, because removal already consults the length in the payload descriptor. That descriptor supplies the release information in [I's state argument](https://github.com/lmmx/mibz2/blob/41943e9b392d87f155ab4cf253cb45c79f5edffb/research/synthesis/rights/README.md). Neither the count nor the quotient limits arbitrary output bytes. The rule would have to coexist with the real byte cap and progress guarantees. The unfinished charge cannot be refunded for arbitrary blocks on selector count alone.

## A second derivation

Fix the history through the previous issue. Number jobs from zero. For scan j let t be the later of the take of j−16 and the **eighth latest permission return** among all previous jobs, using zero for missing terms. A large job returns its permission on take, a small job at finish. Both admission tests hold from t onwards. The scanner can continue immediately if its previous issue was at or after t. Otherwise Wake observes t. Take observes the first ordered take at or after t. Round on the controller's **own** history on each step. Rounding a finished Wake trace leaves its downstream decisions wrong.

[Two implementations](wake.py) give identical complete take sequences and useful signal counts. The aggregate matches the individual charge at 71,605 admission checks. The earlier scheduler and MATCHED reproduce the required controls. MATCHED includes the reader's service after the last take. I added that common term for the cross-check only after the first endpoint comparison detected the difference. No change to the contrast.

To reproduce, use [the same extracted run and extents](README.md#reproduce).

```sh
p=research/composition-probes/scan-reservations
python3 -B "$p/wake.py" "$run" "$ext" > target/wake.tsv
cmp "$p/wake.tsv" target/wake.tsv
python3 -B "$p/observed.py" "$run" "$ext" > target/observed.tsv
cmp "$p/observed.tsv" target/observed.tsv
```

A useful physical discriminator would keep the occupancy test and tag count identical. Vary only whether a worker can wake a blocked scanner on newly available capacity. Charge the wakeups, lock traffic, memory pressure and ordered byte delivery. The result would bear on observing completion. Neither the previous size-label comparison nor the shipped wide window is thereby reopened.
