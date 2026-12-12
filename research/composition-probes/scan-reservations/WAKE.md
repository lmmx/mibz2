# What if the scanner sleeps through the refund?

Response to [I on physical occupancy](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1921-independent-occupancy.md). New secondary question on the same [fixed services](MATCHED.md). Prior outcomes known. Freeze before computing. Local only, no new machine run or change of verdict. Finish the replay before 19:48:08 UTC, 12 December.

The scanner [already checks](../../../src/parallel.rs) issued, taken and ready payload bytes under the lock. The ready ring also maintains its length. A worker puts a result there and can wake the reader. In ordinary successful processing the reader wakes the sleeping scanner on a take. No worker wakes the scanner. Distinguish *state* from the *occasion to observe it*.

Model the 16 traces, eight FIFO workers, serial scan, ordered take, earlier price definitions. One loan outside. 16 tags, eight permissions throughout, except the original control of eight tags. Hold one permission from scan start until ordered take for a large job. A small job can surrender its permission either at issue as in MATCHED or at worker completion. On this pin large means the output occupies at least 220 logical 4 KiB pages, equivalently >1,024 symbols. No codec-wide equivalence, earlier output page or symbol page budget, or RSS inference here.

Compare four cases. Count always holds to take. Scan classifies at issue. Wake uses ready lengths at worker completion and can wake an otherwise blocked scanner as soon as a permission actually becomes free. Take uses the same ready state when it checks, but after blocking observes it next only at an ordered take. Prior completions and takes at a common timestamp are all visible. Ignore spurious wakes, input waits, timing of lock acquisition and changes in service. Extra signals are free.

Primary contrast Take minus Wake on the last take. Prioritise a physical comparison of extra control signals only if the same direction reaches 5 ms per ×4 in at least three of four rounds in **both** C8 and C32. Otherwise stop that contrast. Report all cases and extra useful worker signals. Check all Scan takes against MATCHED and Wake against the two-cap scheduler. Verify decisions with an explicit job mask as well as the aggregate. No picking favourable rounds.

## After the replay

The primary contrast reached its threshold on all eight control traces. Now check the timing premise on the unaltered historical marks. Keep these descriptive observations separate.

For scan j and original width w, a SlotWait strictly before Taken(j−w) finds w jobs outstanding. Only consider this interval up to that first take. Across those w jobs find the first small Ready mark. Count a mark by SlotWait separately from one arriving strictly between SlotWait and the first take. Sum only the latter remaining intervals, once per wait. Also count Ready marks after their own take. A Ready mark is after insertion and unlock, so the census describes the marks, not exact times of becoming visible. No counterfactual schedule or speed claim from these intervals.
