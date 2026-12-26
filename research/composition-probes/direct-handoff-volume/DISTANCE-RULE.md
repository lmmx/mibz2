# How much could remain in a private cache at pickup?

26 December. Follow up [the worker paths](PATH.md) and [joint
assignments](JOINT-RULE.md). Holding on to the **same thread**
through an arbitrary number of jobs is a very loose surrogate
for reuse. Measure a necessary condition in a capacity model. No
new hardware evidence. No assumption about scheduler frequency.

Searches at `a60552acc` include `private cache`, `same core`,
`intervening work`, `tape eviction`, `reuse distance`,
`handoff locality`, `worker-local`, `hot finish`, `tape residency`,
`page tape`, `chase_pages` and `last touch`.
The [earlier memory reconstruction](../../../docs/journal/2026-11-18-astra-d-memory/README.md)
uses actual line traces on another decoding path. The
[separate tape stop](../chunk-congruent-placement/README.md)
remains in force. No allocation change, spelling change, padding
experiment or worker assignment policy.

## Model to check

* Use all 52 recorded orders, original releases, both arms, layouts
  and held inputs. One worker per private cache, no migration,
  perfectly packed bytes, full associativity, write allocation and
  least-recently-used replacement. No prefetch, bypass, compression
  or competing threads. Give the job the whole cache at publication.
  No part of its payload is referenced by any intervening job.
  Distinct visible output positions never overlap a scratch buffer.
  These are conditions on a model, with no conversion to bus traffic.
* An intervening finish has to produce its own disjoint output. Sum
  those lengths Y. For its scratch count only the tape of the
  Program it reads. For an intervening Program plan take the tape it
  writes and, only on the rank route certified by the link oracle,
  all four-byte link positions it writes. Zero scratch for the
  other routes. Keep the **maximum** scratch charge B of any one
  intervening job. No adding the same reusable storage twice.
* For cache capacity C and logical stock V, at pickup at most
  `min(V, max(0,C−Y−B))` bytes can remain by this account.
  Use zero on a different worker. Also bound the tape alone.
  Compare 32, 256, 512 and 1,024 KiB, with 256 as primary.
  Count the limiting cases of zero capacity and no eviction.
  Actual live data can be smaller even with no intervening work.
* On each fixed original assignment compute Y and B on the actual
  worker. Independently, for each plan find the cheapest possible
  path on [the event graph](volume/paths.py). Retain nondominated
  (Y,B) pairs at each reachable event. All costs are nonnegative,
  additive in Y and monotone in B. Check every maximum and minimum
  with explicit small legal assignments and the reachability
  results with cache capacity removed. Report the sum for original
  switchers separately. This is a ceiling on a **newly local**
  opportunity. The separate paths need not be jointly attainable.
  Differences of two residency ceilings are not bounds on saved
  misses. For sensitivity also omit the link charge, then count
  only output. At 34 MB per ms compare new opportunities to the
  original U debit of 0.620 ms.
* Expect 256 KiB to rule out at least half the individually movable
  switched stock on all four ×4 orders at ten, with fewer than
  21.08 MB left in at least three. Expect over half the original
  same-worker **non-immediate** stock to have zero private room on
  at least three, and losing the link charge to add at least 1 MB
  of individual switched opportunity on at least two. On the long
  held prefix expect less than one third of the movable switched
  stock to fit, all four. Keep misses. Use the result to decide
  whether a tighter simultaneous calculation could change the paper
  price. No hardware gate or build changes.
