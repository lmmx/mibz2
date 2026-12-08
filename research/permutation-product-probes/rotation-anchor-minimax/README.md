# Optimal anchor placement for a unit rotation

`anchors.py` supplies a small exact selection oracle for p(x)=(x+1) mod n.
It returns original-coordinate anchor intervals and first-return navigation;
it does not build or hide the emitted label words.

```python
from anchors import construct, minimum_components, optimum

assert minimum_components(68, 4, 17) == 4
anchors = construct(68, 4, 4)
assert anchors.intervals == ((0, 1), (17, 18), (34, 35), (51, 52))
assert anchors.next_return(51) == (0, 17)
assert anchors.histogram() == {17: 4}
assert optimum(68, 4, 4) == {
    'min_max': 17, 'min_square_sum': 1156, 'max_max': 62,
}
assert construct(68, 4, 4, skew=True).histogram() == {2: 3, 62: 1}
```

The two choices have identical permutation, n, anchor count, component count,
mean return, and arbitrary unchanged source labels, but different worst returns.
This is a controlled structural counterexample, not a timed consumer comparison.
The exact proof, representation costs and scope are in the
[receipt](../../../frontier/atlas/products/2026-12-02-rotation-anchor-minimax.md).

The count c is **cyclic**. `AnchorSet(6, ((0,1),(5,6)))` has two linear intervals
but one cyclic component, histogram `{1: 1, 5: 1}`. The canonical constructor
starts with an anchor run and ends with a nonempty gap, so its c components
are exactly c linear intervals. Full anchors use convention c=1.

Run `python3 research/permutation-product-probes/rotation-anchor-minimax/check.py`
from the repository root. It uses only the standard library and imports the
existing labelled first-return implementation for the integration check.
See `registration.md` for the frozen finite budget and `data/run1*.json` for
raw counts and resource accounting. `data/run1.stderr` is intentionally empty.
