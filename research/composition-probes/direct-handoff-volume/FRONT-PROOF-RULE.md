# Which notifications can still reach an enrolled waiter?

26 December, after [the broadcast counts](WAKE.md). Follow up on
price N. No new decoder change, executable arm or collection.
Additional searches included `Pool::take`, `finish assignment`,
`prefix progress`, `prefix wake`, `wait predicate`, `sleeper`,
`Condvar::wait`, `full window` and `pending front`. Keep the same
source and the existing trace hashes. The first broadcast check
matched successful waits to increment numbers. It did not check
the positions of waits in the sequence of publications and
assignments, or prove a wake redundant.

## Conjecture on the source

A waiter enrolls only with its current front missing and either
a full window or all plans already issued. Until an event makes
a notification necessary, the plan at that front remains missing,
the front cannot advance and the number issued cannot decrease.
Consequently no enrolled waiter still in the current generation
can exist at a finish assignment. Only the earlier publication at
the missing front can break that invariant on ordinary success.
Even that publication can have an enrolled waiter only with a
full window or no plans left to issue. Keep all terminal broadcasts
and all predicate checks. Include spurious returns and the possible
gap between unlocking and the wait syscall.

Test it on paper for arbitrary widths, partial epochs, cancellation
and growth. Use a small finite-state check of the **existing** queue,
labelling the preconditions of broadcasts inside successful epochs.
A state must respect every transition without relying on progress
speed. Waiting and notification are logical events. A thread that
has been notified may delay its next lock arbitrarily. Require
no newly eligible sleeper to depend on a finish assignment and no
enrolled sleeper at a front publication with space to issue. Require
reachable positive examples of **both** reasons for a wait. Dropping
either reason should miss an example. Report the smallest witnesses.
Refute the conjecture on any counterexample, even if rare.

## Predictions to check on existing evidence

* If a thread entered a condition wait on generation j then the
  broadcast incrementing j to j+1 must be a plan publication.
  This includes `EAGAIN`. So generations with observed waits must
  be nonconsecutive, and none may be the final broadcast slot.
  Require at least one sequence of N assignments and exactly B−N
  publications meeting the observed wait slots and the grammar
  `[publication? assignment]` repeated N times. Slot zero is a
  publication. A feasible sequence does not identify the actual
  sequence. Check all twelve traces. No new collection or best subset.
* At the reference [replay](DISPATCH.md) prices count publications
  satisfying either precondition. Expect fewer than 25 on ×4 at ten
  workers, allowing for final plans. Force no change to scheduling,
  service or wake timing. Also report one and eight and all the
  original service shapes. One worker still has no *other* worker
  to wake.
* Update the paper price only. Original `N` gave 0.410 ms as
  a generous ceiling, 0.070 ms gross and 0.090 ms for tracking
  sleepers. Keep the ceiling and scale that gross by the fraction
  of broadcasts proved redundant in the reference replay. Price
  deletion of the finish notification alone with no extra data
  or branch. If guarding publications also, charge 10 ns per front
  publication under the lock as fully exposed. Use the original
  discount of 0.8359. Give the break-even cost of that guard.
  Expect under 0.06 ms adjusted in each case. Do not add the two
  overlapping alternatives. No changes to the three selections or
  physical decision. No claims about the performance of a new build.
