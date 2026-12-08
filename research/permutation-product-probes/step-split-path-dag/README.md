# Split a contracted path at an original transition

`Paths.split(path, k)` returns exact prefix and suffix path handles. It locates
the intermediate original row by `start + paths.node(prefix).delta`, without
expanding the path's byte word. `k` counts original transitions, including
empty-labelled transitions, rather than bytes or contracted directory edges.

```python
from paths import Paths

p = Paths()
path = p.concat(p.leaf(1, b""), p.leaf(-1, b"ab"))
left, right, cost = p.split(path, 1)
assert p.node(left).delta == 1
assert p.expand(left) == b""
assert p.expand(right) == b"ab"
```

Run from this directory or place it on Python's import path. `paths.py` imports
the existing sparse Band/Domain/Words reference through `first_return.py`.
Its path arena implements that constructor's `nodes`/`concat` interface, so
first-return construction retains path geometry as well as the shared byte DAG.
No existing source or production implementation is changed.

`BudgetWalker` consumes a certified return directory for exactly k original
steps from a retained starting row. Full edges advance to retained rows; a
final partial edge may end outside the anchor set. The returned interior row
is **not** automatically resumable in that directory. `split` also returns the
suffix handle, which a caller can retain for continuation; finding a named
interior anchor's step offset is a separate operation.

The full contract, proof, counterexample, costs and limitations are in the
[receipt](../../../frontier/atlas/products/2026-12-02-step-split-path-dag.md).
This is an exact reference operation, not a compactness or decoder speed claim.

Reproduce the finite checks and structural witnesses:

```sh
python3 research/permutation-product-probes/step-split-path-dag/check.py
```

`data/finite.json` retains the original run, source SHA-256 values, deterministic
seed, environment, 4,629 permutation/anchor cases, 395,407 budgeted queries,
41,756 cuts, 16 invalid rejections, and balanced/skew DAG witnesses. Runtime and
Python allocation fields vary on replay. The pre-data contract is unchanged at
commit `35956780` in `INVESTIGATION.md`.
