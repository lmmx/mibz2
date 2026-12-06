# Minimum translation-band orbit ranking

The standalone `conjugacy.py` reference accepts a single-cycle permutation as a
validated translation-band partition of [0,n). It builds a minimum-band map q
satisfying q(p(x))=(q(x)+1) mod n. Its inverse retains exact original coordinates.

```python
from conjugacy import Band, Label, build

ranker = build(5, [Band(0, 4, 1), Band(4, 5, -4)])
assert len(ranker.q) == 1
assert ranker.power(3, 10**20 + 3) == 1
assert ranker.power(3, -1) == 2
labels = ranker.transport([Label(0, 2, b'a'), Label(2, 5, b'BC')])
assert labels.emit(4, 3) == (2, b'BCaa')
```

A valid multi-cycle permutation raises `MultiCycle`, which is an unsupported
operation regime, not a decoder rejection. `ChainLimit` refuses materialisation
when K exceeds `max_chains`, and says nothing about whether p has one cycle.
The map validation and analytical K prediction happen before chain allocation.
`certify` validates a supplied candidate q and checks it against every possible
phase of the constructed orbit rank through one interval overlay.

`transport` pulls the original source words into orbit-rank coordinates. `emit`
takes an original-row mark and an **original-step** budget. Labels may be empty
or multibyte; the endpoint and bytes both remain exact. `max_bytes` limits output
size; it does not bound the number of label-range visits. All directory/word data,
construction scratch and output copies are additional paid space. There is no
packed layout or measured speedup claimed. The dataclasses are reference data;
caller-forged or mutated internal state is not independently validated by every
query. Public `build`, `transport`, `certify` and query arguments are checked.

Reproduce the source-pinned finite result:

```sh
python3 research/permutation-product-probes/interval-conjugacy-certificate/check.py --check
```

See the [receipt](../../../frontier/atlas/products/2026-12-02-interval-conjugacy-certificate.md)
for the exact minimum, its proof, the two-band obstruction and full cost regime.
