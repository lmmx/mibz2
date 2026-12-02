# Certified uniform run-divisor quotient

This reference constructs a smaller stable LF/FL permutation directly from
canonical BWT-column runs, with exact original-coordinate queries and marked
forward output. It needs no original n-row permutation or orbit transcript.
It extends the periodic-column identity already used in `src/open/lanes.rs`
to arbitrary last columns and gives its maximum uniform reduction certificate.
The scientific disposition is **PASS: exact operation with scoped cost bounds**,
not a consumer speedup, corpus finding, decoder price or production change.

The complete proof, costs, limits and source pins are in the
[product receipt](../../../frontier/atlas/products/2026-12-02-run-gcd-quotient.md).
`registration.md` was committed before implementation and measurements at
`adf73842`; its decision rule has not changed.

## Operation

```python
from quotient import build

product = build([(ord('b'), 6), (ord('a'), 12), (ord('c'), 6)])
assert product.divisor == 6
assert len(product.fl) == 4
assert product.n == 24
output = product.emit(7)  # 24 pre-RLE1 bytes, original-coordinate marked row
assert product.backward(product.forward(7)) == 7
```

`build(runs, divisor=None)` validates canonical `(byte, positive length)` pairs
and u32-bounded total size before allocating a reduced column. It takes the
maximal divisor by default; a specified divisor must divide every run length.
Results produced by `build` provide `forward`, `backward`, `label`, and `emit`.
Queries use original coordinates, retain the residue, and reject invalid rows.
The source label is `L[FL[x]]`, so `emit` first advances and then emits `L[row]`.
It repeats and truncates the marked cycle to exactly n bytes, including when
an arbitrary column's cycle length does not divide n. These bytes precede RLE1;
they are not necessarily the final decompressed byte count.

## Reproduce

Run from this directory or from the repository root:

```sh
python3 research/permutation-product-probes/run-gcd-quotient/verify.py
```

`checks.json` is deterministic, including SHA-256 pins of both source files and
the frozen registration. `resources.json` records one execution's resource
usage: 2.97 seconds elapsed, 2.92 seconds CPU, 12,540 KiB maximum RSS. These
are verification costs, not a comparison between decoder implementations.
The verifier has a stable-sort dense oracle independent of the constructor's
counting-sort algorithm. It checks all divisors of the run gcd and maximality
against aligned constant groups for every divisor of n, then checks original
LF/FL coordinates, labels, cycle multiplicities and marked output.

- All 8,190 binary columns through length 12 and 9,840 ternary columns through
  length 8; every marked row.
- 762 expanded binary columns and 300 seeded expanded random columns; all
  coordinates/cycles, every small mark and three marks per larger column.
- Total 19,092 columns, 829,168 coordinate rows, 21,013 cycle comparisons,
  203,096 marked outputs and 77,654 maximality checks; zero failures.
- 32 rejected invalid constructor/query inputs and two explicit scope
  counterexamples.

One initial resource-wrapper invocation found `/usr/bin/time` unavailable and
did not execute the verifier. The successful run uses Python's `resource` and
`subprocess` modules. No failed scientific arm or prior verdict was overwritten.

## Next useful action and stop

A constructor/composition investigation can inspect **already available** run
lengths, compute their gcd, and only consider reduced construction when q>1.
Its first discriminating check is exact q>1 prevalence and the saved table work
against selection/extraction cost on its pinned workload. If q=1, this uniform
certificate offers no reduction. No new benchmark or successor claim is needed
merely to keep this operation available. The present bounded contribution ends
with the exact primitive and its limits; real prevalence and paid performance
remain unknown.
