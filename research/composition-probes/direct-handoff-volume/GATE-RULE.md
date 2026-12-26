# Does a full window actually strand workers?

26 December. [Reference replay](DISPATCH.md), [wake condition](FRONT-PROOF.md),
[52 recorded orders](RECYCLE.md). The reference prices left no early
hole on ×4 while a 5 ms delay could cause one almost anywhere. The
separate system-call traces found more wait generations than the
normal replay. Neither predicts whether the window **did** bind on
the recorded orders. Those orders were used for buffer accounting.
There are no time samples. This reading tests an admission predicate
without changing the window.

Previous evidence searches at `a60552acc` include `head of line
blocking`, `prefix vacancy`, `last worker`, `full window`, `ready
front`, `missed wakeup`, `plan queue`, `wait frontier`, `same worker`
and `local-finish-schedule`. Keep all stops including the scanner,
arrival, window, placement, first-touch and worker-release records.
Only [this successful epoch](../../../src/placed/contiguous.rs)
has the four logged transitions used here.

## Before counting gaps

Let D be the actual worker width, W = 4D, N blocks. Number plans
from zero in issue order, finishes from zero in pickup order.
A place has a recorded job from issue through publication or from
pickup through return. Look at the state **after** each event and
before the next, with no weight by time. An assignment could still
be legal even when the log next shows a completion.

1. Check the original digests, input, epochs, bounds, complete
   transitions and worker histories. Classify states into finish
   ready, new plan allowed, early full window waiting for a plan,
   last plans waiting for a plan after all issues, and final
   drain after all pickups. An unavailable state can have zero
   vacant places. A vacancy can be a worker between requests or
   even yet to arrive. Count workers who already held at least one
   job separately. None of these states proves a sleep.
2. Independently identify a blocked front i by event positions.
   It begins at the later of pickup i−1 (or before all jobs) and
   issue of plan min(i+W,N)−1, **only** if that precedes publication
   i. It ends at that publication. Validate the exact same partition
   by an event walk and a small exhaustive test. Outside these
   intervals either some assignment is legal or every finish has
   been picked up. Within each interval vacancies cannot shrink.
   Count separate fronts and peak vacancies per front. Include
   highest pending logical payload, held until that front opens.
   Show which activities still have jobs, especially before the
   final publication and at last pickup. Do not add peaks.
3. On the twelve multi-worker ×4 orders (two arms, both layouts,
   requests 8, 10 and 20) predict **at least six** exhibit an early
   blocked front with a vacant previously assigned worker, and at
   least **two** have an early state with just one job left in
   service. Expect <5% of fronts per such call to show early
   vacancies, and >1 MB of pending logical payload in at least one
   early interval on each affected call. Predict a late vacancy on
   at least eight of twelve and at least two live finishes at last
   pickup on at least six. For comparison show the held cases,
   ×1, the long prefix and single-worker calls. At one worker
   there can be no such vacancy. A missed prediction stays a miss.
   If the two interval calculations disagree, make no inference.
4. A real example rules out universal absence of an early gate
   under ordinary code and these inputs. Zero observed examples
   leaves the injected-delay example as a sensitivity. Neither
   outcome puts a probability or duration on the target, changes
   the [three selected interventions](PRICES.md), nor justifies
   a wider window.
