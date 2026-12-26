# What if every finish could choose its worker?

Even an assignment that knows the entire future can keep only
**7.90–16.98 MB more** of the 190.95–200.45 MB handed across workers
on the four ×4 request-ten orders. The constraint here is important.
Every job keeps its place in the order and every **plan** keeps its
worker. All **finish** assignments are free to change. Delaying work
or announcing lengths earlier changes that problem.

[Rule](LOCALITY-RULE.md) at `18819ec3a` · [Certificate rule](CERTIFICATE-RULE.md)
at `f599f856e` · [Exact optima](volume/certificate.txt) ·
[Storage definition](VOLUME.md). This is an upper limit for one kind
of scheduling freedom on [untimed orders](RECYCLE.md). There is no
equivalence between a different thread and a DRAM transaction.

| ×4, ten requested | Changed worker, MB | Gain by moving into idle intervals | Best joint gain | Independent upper estimate |
|---|---:|---:|---:|---:|
| Default control | 200.45 | 9.77 | 16.98 | 68.59 |
| Default S | 193.58 | 10.25 | 13.92 | 67.04 |
| JCC32 control | 190.95 | 4.53 | 7.90 | 55.01 |
| JCC32 S | 199.53 | 7.39 | 12.87 | 67.11 |

Gains are additional logical MB on each order. The independent estimate
lets every worker pick the best of its own finishes, respecting all
fixed plans, without requiring any of the remaining finishes to fit
anywhere. In all four cases this leaves too little room to complete
those other jobs. Between 54.0% and 62.1% of transferred bytes already
have a plan on the desired worker overlapping the finish. Allowing for
that worker's existing finishes as well, only 2.79–5.87% have room for
a direct move. Those moves can conflict with each other too.

* At ten requested, the joint optimum recovers **4.14–8.47%** of
  the transferred bytes. All twelve concurrent ×4 orders are below
  the 15% forecast. At one place nothing changes hands.
* Held 256 recovers 2.53–11.42 MB of 75.35–88.01 MB. The long prefix
  recovers just 0.98–3.55 MB of 933.88–1,006.69 MB. This is under
  0.4% of transferred bytes in every long-prefix order.
* At the original illustrative 34 GB/s and 100% exposure the ×4
  ten-request gains are 0.232–0.499 ms. Even this extreme leaves
  a loss against the 0.620 ms debit. At a quarter exposure, the
  projected loss is 0.495–0.562 ms. It stays negative on all
  twelve concurrent orders. No discount on losses. Keep U behind
  S, T and D. None of these prices accounts for moving an earlier
  job, doing a different amount of work, or crossing different
  cache lines.

## Two ways to check the maximum

The [sweep](volume/locality.py) splits wherever no finish spans the
gap. For each start it knows the next index at which each occupied
worker becomes available. Two assignments with the same such state
offer identical future choices. Keep the one with higher retained
stock. For pruning, bound remaining stock by the independent
weighted interval optimum for each worker. Fill only gaps in the
original assignment for the initial feasible solution.
[Small enumeration](volume/locality-test.txt) checks all
2,640,716 legal assignments on 20,001 small orders and 1,200
additional cases. Both simpler bounds were loose on 68 cases.

The independent [certificate](volume/certificate.json.xz) works on
all 52 orders. It supplies a feasible complete witness including the
jobs that still change hands. Each worker may take at most one job
covering a given event. Charge that joint constraint a nonnegative
integer price. Subtract each covering price from the reward for using
that worker, take the best remaining reward per job, then add the
prices once each. This cannot underprice any feasible assignment.
Compute with rewards scaled by 2³⁰. Floor the final bound in bytes.

In one group, check two separate bounds according to whether a
specific finish goes to one worker. The larger must still equal
the feasible result. There are 10,589 groups, 10,590 leaves and
36,386 nonzero prices. All 52,704 worker choices check against
the independent eligibility masks, full event order, free stack
and vector history. [Negative checks](volume/certificate-test.txt)
rejected 31 invalid records. The [price finder](volume/find_prices.py)
uses a numerical solver to suggest prices and witnesses. No solver
output is trusted by the [integer verifier](volume/certificate.py).

## Reproduction

After [extracting the orders](volume/README.md#following-a-carrier),
verify without installing a solver

```sh
v=$P/volume
python3 -B "$v/test_certificate.py" | diff -u "$v/certificate-test.txt" -
python3 -B "$v/certificate.py" "$d" | diff -u "$v/certificate.txt" -
python3 -B "$v/test_locality.py" | diff -u "$v/locality-test.txt" -
```

Recomputing the sweep can require millions of states for a single
component. To cross-check the full recomputation use

```sh
python3 -B "$v/locality.py" "$d" > "$d/locality.txt"
python3 -B "$v/certificate.py" "$d" "$d/locality.txt" | diff -u "$v/certificate.txt" -
```

Regenerating prices is optional. With SciPy 1.17, run
`python3 -B "$v/find_prices.py" "$d" "$d/candidate.json.xz"`.
Witnesses and prices need not be unique. Reproduction depends
only on the integer checks and equal maxima.

At handoff all 52 optima have independent integer certificates.
The [separate sweep](handoff/locality-partial.txt) was stopped with
39 results written. The first twelve had been compared at 10:28 UTC.
The final full-sweep comparison remains unfinished.
