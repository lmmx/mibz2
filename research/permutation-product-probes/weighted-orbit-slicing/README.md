# Exact weighted orbit slicing

`locator.py` builds powers of a permutation carrying **emitted lengths**, then
locates byte boundaries in a finite number of visits. It never expands a skipped
word. The original words stay outside the locator: lengths may be coalesced when
contents cannot. See the [receipt](../../../frontier/atlas/products/2026-12-02-weighted-orbit-slicing.md)
for the proof, scope, cost accounting and frozen evidence.

```python
from locator import Locator, from_rows

# Row 0 emits nothing, row 1 emits abc; two complete cycles emit abcabc.
words = (b"", b"abc")
index = Locator(from_rows((1, 0), (0, 3)), 2, max_visits=4)
assert index.locate(0, 4, 3).visits == 3
assert b"".join(words[r][a:b] for r, a, b in index.chunks(0, 4, 2, 5)) == b"cab"
```

Run `python3 research/permutation-product-probes/weighted-orbit-slicing/check.py`
from the repository. Its JSON records exactness and structural counts, not speed.
The complete finite execution at source `812a1db2` passed in 7.32 seconds with
14,336 KiB maximum RSS. The first shell resource wrapper did not start because
`/usr/bin/time` was absent; Python `subprocess`/`resource` supplied the same
600-second and 512-MiB execution bounds. No probe assertion failed or changed.

The dense adapters/oracle are fixture work. Real callers provide certified bands,
exact label lengths and access to original labels in matching coordinates. Query
horizons are explicit; output offsets alone do not identify repeated visits.
Python integers are unbounded; no packed-width or overflow refinement is claimed.
The iterator yields base-word slices lazily and performs a locator query per
positive fragment, so empty runs cannot force an unbounded row-by-row scan.
