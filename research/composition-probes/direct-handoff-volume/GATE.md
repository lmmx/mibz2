# When a planner prevents all new work

**The 40-plan limit can bind before the tail.** All four ×4
request-ten orders had a missing front, an already-used worker
without a job and no legal next assignment despite unissued plans.
In three of them one planner was the only remaining active job at
some such point. The [uninterrupted price replay](DISPATCH.md)
never reached the limit. Its zero early wait cannot be relied on
as a general result.

These are [instrumented orders](RECYCLE.md) on a small machine.
The log was written under the existing state mutex and the work
ran under a different CPU quota. No elapsed or scheduling clock
was collected. A worker without a job between two transitions might
never reach `take` before the next event. Classifying those states
does **not** count sleeps or estimate the wait on the i9.

[Rule](GATE-RULE.md) at `5ae2c2257` · [All orders](volume/gates.txt) ·
[Two computations](volume/gates.py) · [Small tests](volume/gates-test.txt)

## The queue identity

Let W be the window, N the block count, i the next unassigned
finish. All finishes are picked up in order. Until i is published,
the next worker can only plan. It cannot plan once the number
issued reaches min(i+W, N). The first state blocked by i therefore
follows the later of two events

1. pickup of finish i−1, or the beginning if i is zero
2. issue of plan min(i+W, N)−1.

If i was published by then, there is no such interval. Otherwise
the interval ends at publication of i. During it no assignment is
possible. Other completions can only raise the count without jobs
and the stock of published data waiting for a finish. That makes
the last state before publication the peak for that interval.
Classify the interval as early when i+W < N and late otherwise.
After pickup N−1, only the remaining finishes can return.

A second walk with just the current assignments and pending set
recovers identical intervals. The two agree on [20,001 small
schedules](volume/test_gates.py), three constructed examples with
2, 8 and 10 workers and all 52 recorded calls. The tests include
a one-transition interval and workers still to arrive.

## What was stranded

Each line pools four calls at a single request across two layouts
and both arms. Count one front per occurrence per call even if
the same block repeats. Vacant means a worker who **already took
a job** has none left while the early window is closed. Sole is
the subset where only that plan is still active and every other
worker has taken at least one job before.

| Input and request | Early fronts | Vacant | Sole | Vacant with Program blocking |
|---|---:|---:|---:|---:|
| ×4, 8 direct | 85 | 75 | 9 | 75 |
| ×4, 10 public | 83 | 76 | 7 | 76 |
| ×4, 20 public | 93 | 82 | 12 | 82 |
| Held 256, 10 | 16 | 14 | 0 | 3 |
| Distinct, 10 | 44 | 41 | 13 | 3 |

At ten, 12–25 of 1,724 fronts on ×4 had an early vacancy per call,
with peak published logical payload of 5.37–7.12 MB waiting in
the blocked window. At most 39 results were ready and held behind
the missing one. **All 233** early vacancies on the twelve ×4
multi-worker orders involved a Program at the front. The long
prefix reverses that pattern. Only three of 41 did. A mechanism
specific to the tiny jobs cannot explain the missing plan itself
on ×4. Short jobs behind the front might still let the window
fill quickly.

## After all plans have been issued

All twelve multi-worker ×4 orders have at least one late vacancy.
At ten, all four orders still have ten active jobs at last issue.
Before the last publication the single remaining planner has
0–4 writers alongside it. At last pickup, 3–6 finishes including
that pickup are still active. These are stages of **one** drain.
At one worker there is no vacancy in any blocked interval.

All six decision conditions met. The full-window gate occurred in
12 of 12 orders with a vacancy (forecast ≥6), in 11 with just one
job left at some early front (≥2). The early vacancy fraction was
below 5% in each, with more than 1 MB peak payload in each.
Each had a late vacancy and multiple active finishes at last
pickup. A fixed larger window would still be vulnerable to a long
interruption and would put more state in flight. Keep the existing
window and the earlier stop decisions.

After the [carrier extraction](volume/README.md#following-a-carrier)

```sh
python3 -B "$P/volume/test_gates.py" | diff -u "$P/volume/gates-test.txt" -
python3 -B "$P/volume/gates.py" "$d" | diff -u "$P/volume/gates.txt" -
```

`states` counts transitions with a particular following state
except after the last return. A finish-ready or plan-ready state
says the predicate would permit such a job if asked. `fronts`
reports maxima over blocked intervals, with `vacant` including
unstarted workers and `seen` excluding them. They agree in the
table above. `checkpoint` splits active plans and writes from free
places, pending results and their logical payload. State counts
must never be converted into percentages of elapsed time.
