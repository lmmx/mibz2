# Anchor components and the optimal return horizon

Baseline: 4806dd53761e9683208bef209b1a1e68aacb5310. Primary source:
research/labelled-interval-contracts/README.md and first_return.py. The existing
reference proves total return-step conservation; this investigation asks what
that mean does not determine and gives an exact anchor-placement oracle in a
restricted, explicitly computable family. Existing rotation return-query work
(PR #2337) evaluates supplied anchors; this operation chooses anchors.

## Frozen contract and decision rule

Let p(x)=(x+1) mod n on original coordinates [0,n), n>=1. Choose m nonempty
anchors, 1<=m<=n. For m<n, c is the number of cyclic anchor components (not the
linear interval count of a wrapping component), 1<=c<=min(m,n-m). Return time
is the first positive step to another anchor. Seek the exact minimum of the
maximum return time and, separately, the sum of squared return times, over
all anchor sets with those n,m,c. Supply an O(c)-record anchor constructor and
an exact inverse query: the minimum number of components to meet horizon H.
The constructor may choose a rotation with 0 anchored and n-1 unanchored, so
its c cyclic components are also exactly c ordinary half-open intervals.
Full anchors are a separate case with all returns one; empty anchors rejected.

Proposed falsifier: enumerate every nonempty subset through n=12, independently
walk p, and compare extrema grouped by n,m,c to the formula and constructed
witness. Check all horizon decisions H=1..n+1. Test original-coordinate return
queries and exact emitted words against the existing labelled first_return
reference on every subset through n=7, under row-distinct and alternating-empty
labels. Retain a paired balanced/skew witness matching n,m,c,p,labels and mean
but with unequal maximum return, plus a huge symbolic case without row
materialisation. Invalid integer/range/component/horizon inputs must fail.

Only a proof plus zero failed differential assertions supports an exact
structural operation. No timing, decoder improvement, arbitrary-permutation
optimality, BWT image validity, compact label storage, or novelty claim. Charge
input/output intervals, query directory, integers, label reconstruction and
worst-case c; compact placement is not a compact emitted transcript.

Budget: 40 minutes analysis/implementation, at most three executed checker
invocations, cumulative 120 CPU seconds and 512 MiB per invocation. Retain
failed evidence and amendments. No production, queue, catalogue or rule edits.
