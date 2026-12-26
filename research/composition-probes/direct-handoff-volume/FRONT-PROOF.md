# A finish assignment cannot be the first wake a worker needs

**All 1,724 ordinary finish broadcasts in a successful one-epoch
×4 call are redundant for condition-variable progress.** The
[replay](DISPATCH.md) also finds only five of 391 front publications
meet the necessary wait conditions at ten places. The first number
follows from the source. The second depends on the schedule. Neither
is a time saving. This is a paper result for [price N](prices.txt).
No fourth change was built.

[Predictions](FRONT-PROOF-RULE.md) at `62ce05898` ·
[Checker](retire/enrolled.py) · [Results](retire/enrolled.txt).

## The invariant

At [the only wait](../../../src/placed/contiguous.rs#L351-L380)
a worker holds the state mutex. It enrolls with a missing plan at
front i, no terminal condition and either all plans issued or the
4D window full. Count it as enrolled until a notification covers it
or it returns spuriously. Include the time between unlocking and
the kernel wait. Once covered it can take arbitrarily long to get
the mutex back.

Fix such an enrollment. While it is uncovered, consider the first
change that could make work available.

1. Finishing a write only returns a buffer. An out-of-order
   publication does not fill the missing front. Neither changes
   issuance or enables a waiting take.
2. The front cannot advance without its pending buffer. At this
   front no further plan can issue. The only way to make a normal
   take possible is to publish the missing front. That publication
   still sees all plans issued or a full window.
3. [Publication](../../../src/placed/contiguous.rs#L389-L409)
   under the mutex notifies all on that exact transition. It
   covers every enrollment considered above. No new worker can
   enroll while the front is ready, even if the publisher has
   not yet made its next take.

Thus when a finish takes the buffer and advances the front, no
uncovered enrollment remains. This also holds on a sequence of
already-ready fronts. Removing the notification at each such
assignment leaves the argument intact. Even a front publication with
room to issue another plan cannot cover an outstanding enrollment.
Testing the two blocking conditions at publication would suffice.
There is no need to count sleepers. The converse is false. A full
window is compatible with all workers still busy.

The invariant refers to eligibility for progress, without promising
a particular worker order. A thread released earlier can run late,
lose a race, and enroll again. The new enrollment has the same
protection. The [Rust counter](WAKE.md) handles the unlock race.
It cannot wrap here. There are at most 16,384 candidates, ten workers
and a fresh pool for each epoch. Even two notifications a block,
one for a size refusal and one cancellation per worker are far below
2³². Preserve the predicate loop and all cancellation, failure and
capacity notifications. On failure the pool stops issuing work.
In particular a cancel can release its lock before broadcasting.
There is no successful assignment past the failed flag. A new epoch
can inherit pending buffers but no waiters. The prior scope finishes
before rebinding, so the induction starts again with none enrolled.

## Checks against failures of the argument

The [small queue](retire/enrolled.py) tracks the front, next plan,
set of ready buffers, count of busy writers and uncovered waiters.
In-flight plans are the complement of ready buffers in the issued
window. A released worker is eligible to take a later job, with no
constraint on how long it might be delayed. The model allows
spurious returns. It explores all orders of these transitions for
27 successful systems with one to three workers and up to 4D+2
blocks. Across 15,431 states none of 6,339 finish assignment edges
found an uncovered waiter. Both reasons for a wait were necessary.

* Two workers, two blocks. Plan 1 publishes before plan 0. The
  available worker can now park. Publishing 0 must wake it even
  though the eight-plan window is far from full.
* Two workers, nine blocks. One holds plan 0. The other can publish
  1 through 7 and park. Publishing 0 must wake it even though plan
  8 remains to issue. Waiting for a later event loses this opportunity.

## A trace check without inferring a schedule

In an ordinary run each notification slot contains a publication
at the front or a finish assignment. Each observed wait on generation
j requires slot j (increment j to j+1) to be a publication. This
applies to a racing wait too. A publication must be followed by its
finish assignment. Consequently no two observed generations can be
adjacent and none can be the final slot. All twelve traces passed,
with 118 distinct generations counted within ×4 calls and 31 within
the short prefix calls. Of those, 25 and one respectively have only
`EAGAIN` returns. All source, recording and tracing limitations in
[the wake census](WAKE.md) still apply.

A stronger consistency check groups notifications into a publication
and the finish assignments up to the next publication. Each group
has 1–4D assignments. No further plan can issue during such a group
without a missing front, which would force another publication before
that front advances. Mandatory publications, including slot zero,
partition the slot string into segments. Include the end as a final
boundary. A segment of L slots holds between `ceil(L / (4D+1))`
and `floor(L / 2)` groups. Every count in the interval is possible
in this grammar by distributing the spare slots. Require nonempty
intervals and require the sum to admit exactly B−N publications for
B broadcasts and N blocks. The [reader](retire/enrolled.py) checks
the interval formula against 40,950 small strings and constraints.
All trace counts fit. This is a falsifier, not identification of the
actual publication slots.

## How much to spend

The original replay issues a plan while the current front is missing.
At a publication use only plans issued strictly earlier. The replay
processes simultaneous completions before assigning more work.

| ×4 places | Publications at front | All issued | Full window with plans left | Any idle place just before |
|---|---:|---:|---:|---:|
| 1 | 1,724 | 1 | 0 | 0 |
| 8 | 411 | 3 | 0 | 3 |
| 10 | 391 | 5 | 0 | 5 |

All five service profiles give two to five opportunities at ten.
The observed traces have eight to 24 distinct wait generations per
×4 call. The projection of five cannot serve as a bound for a
preempted or traced schedule. Keep the analytic bound and the
replay separate.

Keep the original generous 0.410 ms ceiling and 0.070 ms gross
paper price for N. Its original 0.090 ms charge for a sleeper
counter made it unattractive. At 2,115 broadcasts in the reference
replay, deleting 1,724 without adding state leaves **0.04770 ms**
after the same composition discount. Also testing the two predicates
on all 391 publications for 10 ns each would leave **0.05511 ms**
total. The extra predicate breaks even at 32.67 ns per publication.
Both estimates meet the under-0.06 ms forecast. Neither includes
a measured price of serialization. This evidence changes the
explanation for N but leaves the current ordering intact.

After [the broadcast checks](WAKE.md), reproduce from the same logs.

    python3 -B "$P/retire/enrolled.py" "$S" | diff -u "$P/retire/enrolled.txt" -
