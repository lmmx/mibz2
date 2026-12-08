# Modular first returns without a row table

`rotation.py` is a standard-library reference for one explicit regime: a modular
rotation `p(x)=(x+d)%n`, one contiguous anchor interval `[lo,hi)`, and a constant
finite byte word on every source row. It constructs exact first-positive-return
bands, an optional marked-row entry adapter, and a paid exact byte consumer.
Coordinates and counts are arbitrary-precision integers; no root package changes.

```python
from rotation import construct
p = construct(8, 3, 0, 4, b"ab")
assert [(b.lo, b.hi, b.shift, b.steps) for b in p.bands] == [
    (0, 1, 3, 1), (1, 2, 1, 3), (2, 4, -2, 2)
]
assert p.walk(1, 3) == (2, b"ababab")
assert p.entry(4).destination == 2
```

The product owns one literal word and four integers per band: original source
endpoints, displacement, and positive original-step count. Its word is the repeat
expression `word ** steps`, without materialization. `walk` explicitly allocates
its requested output; its runtime and memory include every emitted byte and every
shortcut consumed. An empty word still advances the base-step count. Entry from an
anchor has zero steps, and an anchor-free cycle returns `None`. After an entry,
its own repeated label must be emitted before ordinary return consumption.

Build work is `O(B log² n)` bounded-size arithmetic operations, `B <= 3`; this is
not constant-time machine arithmetic for arbitrary integers. Integer operands
have `O(log n)` bits. Storage is `O(B log n + |word|)` bits/bytes respectively,
plus Python object overhead. Output storage and expansion are separate and fully
paid. The marked entry adapter costs another `O(log² n)` arithmetic operations.
The floor-sum implementation uses Euclidean reduction; its mathematical counting
identity, not floating point or a probabilistic hash, certifies first hits.

Run the frozen checker from the repository root:

```sh
python3 research/permutation-product-probes/rotation-return-floor-sum/check.py
```

See `registration.md` for the pre-data scope and budget, `data/finite.json` for
counts/certificates, and `data/resources.json` for budget observations. The
receipt in `frontier/atlas/products/2026-12-02-rotation-return-floor-sum.md` gives
the proof and the exact limits of the result. This primitive does not recognize
rotations inside arbitrary BWT data, choose anchors, compress arbitrary labels,
or establish a decoder performance improvement.
