# Assign the planning and writing jobs together

26 December. [Questions and prices](JOINT-RULE.md) ·
[Full-path bound](CHAIN-RULE.md) · [Order and releases](PATH.md).
Fixed event sequences from the VM. Reassign worker identities, allow
every worker to do either job, keep every release and all queue
transitions. These are bounds on logical reuse. The decoder never
made these counterfactual choices.

## With intervening jobs

**19.81–43.76 MB more could be kept on the planning worker** on
the four ×4 orders at ten. These are simultaneous maxima at fixed
order and releases. Even perfect choices recover just 57.0–63.1%
of the sum of individually movable bytes. Joint use of the workers
limits the gain. Keeping plans on their original workers would give
only 34–40% as much. The [capacity check](DISTANCE.md) gives a
reason to discount path membership alone.

| Layout | Arm | Original local MB | Largest local MB | Gain MB | Gain vs fixed planners | Full / quarter exposure, ms |
|---|---|---:|---:|---:|---:|---:|
| default | control | 73.909 | 117.672 | 43.763 | 2.58× | 1.287 / .322 |
| default | S | 80.779 | 119.630 | 38.851 | 2.79× | 1.143 / .286 |
| JCC32 | control | 83.411 | 103.219 | 19.808 | 2.51× | .583 / .146 |
| JCC32 | S | 74.829 | 112.801 | 37.972 | 2.95× | 1.117 / .279 |

At 34 MB per ms the 0.620 ms debit is covered in three of four
orders at full exposure and none at a quarter. These are gross
prices on additional logical bytes. No guarantee of residence,
a transfer, schedulability online, or time saved. The follow-up
will not displace the three tested interventions.

The ×4 forecasts held. **All four long-prefix fractions missed.**
I expected less than one quarter of the individually movable bytes.
Joint assignments retained an extra 26.06–47.78 MB, 35.9–42.8%
of the individually movable stock. Moving planners matters much
more there than the 0.98–3.55 MB available with planners fixed.
This and the low modeled private-cache opportunity on that input
are compatible. Many choices that keep a worker identity require
intervening jobs.

## Immediate reuse

If planning has to be the last job on that worker before writing,
the best assignment keeps an additional **6.37–13.82 MB** of
logical input to the writer on that worker. The one-pair fallback
had 9.86–17.62 MB left. At the stated 34 MB/ms, even crediting the
entire gain once gives at most **0.407 ms**. The budget for the
simple U policy alone was 0.620 ms. This is an optimistic price
for a much more powerful scheduler. The fixed orders do not test
a policy which changes the order.

Wikidata ×4, request ten, decimal MB. “Room” counts all pairs that
could individually stay local without an intervening job, less the
observed local payload under this same condition. “Kept” is the
largest jointly possible total. Divide gain by room for the fraction
attainable together.

| Layout | Arm | Seen | Room | Kept | Gain | Fraction | Full / quarter exposure, ms |
|---|---|---:|---:|---:|---:|---:|---:|
| default | control | 41.424 | 17.621 | 55.246 | 13.822 | 78.4% | .407 / .102 |
| default | S | 48.338 | 14.468 | 59.725 | 11.387 | 78.7% | .335 / .084 |
| JCC32 | control | 52.521 | 9.856 | 58.894 | 6.373 | 64.7% | .187 / .047 |
| JCC32 | S | 40.073 | 17.577 | 52.364 | 12.291 | 69.9% | .362 / .090 |

All four immediate fractions met the half-room forecast. The
certified fixed-planner gain in [the earlier calculation](LOCALITY.md)
uses a different objective. The same plan can already be local under
that objective and count as **new** here by moving its intervening
job. No adding or subtracting these gains.

## Matching and prices

A worker arrival and every job completion offer one possible next
start. A gap in which everybody is busy breaks every idle link.
Connect each start to all previous supplies that could still be idle.
Pick a distinct predecessor for every start. Taking an earlier
predecessor cannot cause a conflict with a different job on its path
because both the start and end of every job stay in their original
positions. The assignment propagates all the way back to one real
worker release. Restore the worker IDs and replay the queue and
buffer returns before accepting any witness.

For immediate reuse give the edge from planning to writing the
corresponding reward. Each predecessor can pay only once, so
subtract a nonnegative price per predecessor from its edges,
maximize each start separately and add all prices once. This
certifies a schedule when the integer upper bound equals the
achieved value. The [verifier](volume/together.py) also supports
longer paths by summing positive potential drops for each pair.

The [enumerated orders](volume/test_together.py) and
[asymmetric examples](volume/test_joint_prices.py) check the
matching representation. The [whole-path verifier](volume/chain.py)
retains visited nodes only while their paired rewards remain
reachable. [Tests](volume/chain-test.txt) check the path bound
under 1,878 arbitrary price and edge restrictions and compare the
optima to enumeration of 497,571 labelings over 175 instances.

All 52 immediate maxima have witnesses and integer certificates.
The original delayed-reuse search was
discontinued locally on the 23-choice component of the first
eight-worker order. Its first potential bound was 6,126,068 bytes.
The whole-path calculation closed it at 4,329,258. On a different
41-start piece, splitting the proof by which pairs pay overcame
the loose choice of which individual predecessor to use. The
fractional price suggested 4,901,345.5 bytes. Five integer leaves
and a legal schedule establish 4,772,982.

### Two ends of the same path

On two of the larger pieces the single-direction representation
accounted for almost all the states. [Build a prefix and a
suffix](volume/meet.py) from a worker entry to a common sink. The
only useful exterior information besides the boundaries is the set
of endpoints with partners still possible in the open interval.
Add the price of each new job once. Give credit for a pair when
its **second** endpoint is selected, whichever direction that is.
The path can stop exactly when a direct edge joins the boundaries.

The [path enumeration](volume/meet-test.txt) agrees on every path,
predecessor and reward across 99,801 path checks and 1,878 graphs
including restricted choices. The same 175 asymmetric examples
also check the assignment maxima. With original job numbers
in [the column generator](volume/find_meet.py), switch to growing
the suffix once the left boundary is at least the pivot.

| Piece, counted from zero | Forward moves | Pivot | Two-ended arcs including stops | Two-ended states |
|---|---:|---:|---:|---:|
| default control ×4, request 10, piece 11 | 38,288,941 | 1508 | 1,189,113 | 77,365 |
| JCC32 control ×4, request 20, piece 2 | 4,953,755 | 0 | 119,041 | 3,088 |

Both beat the forecast of 90% fewer transitions even including
stops only on the right. Not every pivot works this well. The first
piece exceeded 3,828,894 transitions when starting in reverse or
switching at 1488 or 1476.

In a branch, an extra signed price on a pair is valid if we know
whether the pair pays in that branch. Subtract it whenever the pair
pays in a candidate path. Add it back once if the branch requires
payment, zero times otherwise. No assumption about the sign of
the resulting reward. The [price tests](volume/chain-test.txt)
check 5,634 orientation choices and 1,878 fee choices with signed
prices. Upper verification takes only the price lists, branch
splits and pivot. Every maximum still needs its own legal witness.

### Closing the large components

A fractional path solution can make an integer decision for every
reward. On default control ×4, ten requested, piece 11, the first
matching obtained by rounding predecessor weights paid 7,761,182
bytes against a price of 8,614,370. Splitting that solution on a
predecessor hit a solver warning. I discarded the split. At twenty,
piece 5, rounding gave 6,552,802 against 7,231,336.

[Reconstruct the paths](volume/recover_chain.py) by requiring each
paid pair to use the same worker entry. Assign each remaining job
one entry. If two jobs assigned to the same entry are missing a
direct edge, require an intermediate job with that entry. Read
each path in order and check every edge. This attained both root
bounds without relaxing the checker. [Small tests](volume/recovery-test.txt)
preserved all 2,106 requested pairs across 1,332 reconstructions.

For the seven largest components by expansion the search uses
path columns, five of those reusing the simplex basis. Running the
latter after a fresh solver initially gave an error with different
thread limits. The [incremental search](volume/warm.py) resets the
numerical library's process-local scheduler between solves and
treats every warning as failure. These dependencies are confined
to proposing prices.

## Recheck without an optimizer

[Unpack the orders](volume/README.md#following-a-carrier) into
`$d`. Use Python with assertions enabled. No compiler, new trace
or solver is needed to check the [published proofs](volume/joint.json.xz).

```sh
v="$P/volume"
python3 -B "$v/together.py" "$d" | diff -u "$v/joint.txt" -
```

Each record names the selected predecessor for every variable
start in component order and gives an upper proof. The check
replays the preserved vector and carrier records with the new
worker labels, then compares the achieved reward and bound. Across
52,704 plans and two objectives, all 104 maxima matched. For
delayed reuse, 10 edge and 4 pair splits divide 374 components
into 388 leaves. Of these, 79 need only the sum of rewards,
301 use forward prices and 8 use two-ended prices. Immediate
reuse has 357 trivial and 95 priced leaves.

Optional independent price search in a **new** directory with
SciPy 1.17.0 and NumPy 2.3.5. The incremental search uses private
bindings in that SciPy version. Different search paths may change
the assignments, certificates, secondary scores and leaf counts.
Compare the primary scores (field 9 of `max`), gains and decisions.

```sh
python3 -B "$v/find_chain.py" "$d" "$d/regenerated"
python3 -B "$v/together.py" "$d" "$d/regenerated/joint.json.xz" > "$d/recheck"
for f in "$v/joint.txt" "$d/recheck"
do
    awk '/^max /{print $1,$2,$3,$4,$5,$6,$7,$8,$9,$10}
         /^(compare |miss |decision |sensitivity |over_debit )/{print}' "$f" > "$d/${f##*/}.scores"
done
diff -u "$d/joint.txt.scores" "$d/recheck.scores"
```

A fresh search from the unpacked orders on 26 December gave 830
leaves instead of 840. Verification again accepted 104 assignments
and matched all upper bounds. `joint.txt.scores` and `recheck.scores`
had the same SHA-256,
`ebaa5212523b6b2eb4e72fb135e4b07ebe8c0bdce6eec2bd7f501bdcc151adda`.
This includes the four missed forecasts. A separate fresh-basis
search of the 104-start piece also attained 8,614,370 without
a split. On JCC32 a second writer found the component file already
present and refused to replace it. Only the verified complete
searches enter the comparison.
