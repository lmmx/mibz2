# First-anchor stopping in interval space

This standalone Python reference implements the operation and finite falsifier in
[the receipt](../../../frontier/atlas/products/2026-12-02-return-aware-band-doubling.md).
It changes no decoder code and makes no timing or adoption claim.

The question was frozen in `registration.md` at
`49d1bb59bd0a97803e04ae3b21aa083473191ccb`. The labelled-composition and sparse-coordinate
premises are pinned to `ad5d4003aab95d05926a871748a2597140918b56`.

Run from the repository root:

```sh
python3 research/permutation-product-probes/return-aware-band-doubling/check.py --check
```

`Words`, `Band`, `initialise`, `double`, `build` and `restrict` constitute the reference
operation. They manipulate intervals and a concatenation DAG, never dense rows or
expanded words. `from_rows`, `oracle` and the remaining checker are independent
fixture/validation code; their row and byte materialisation is explicitly outside
the band-only operation. `build` is the public constructor: `double` is an internal
step whose semantic invariant comes from `build`, not a validator for arbitrary
claimed first-return summaries.

`finite.json` is deterministic evidence. `resources.json` records the initial
successful finite run: Python subprocess under a 512 MiB address-space limit and
300-second timeout. Its elapsed time and process RSS describe the checker, not
constructor throughput or packed representation memory. No external input corpus.
The first shell invocation did not run the checker because `/usr/bin/time` was
absent; a standard-library subprocess/resource wrapper supplied these limits.

The all-constant rotation with one anchor is the important obstruction: a two-band
permutation and one anchor generate `2,3,5,9,17,33,64` stopped-map bands at n=64,
although the desired first-return map on the one anchor has one band. The full map
is not a permutation; only unfinished equal-horizon images remain disjoint. This
is why the ordinary permutation composer cannot be substituted unchanged.

No original proof or implementation is claimed for pointer doubling as a general
technique. This contribution supplies the stopped labelled interval contract,
its active-image invariant, reference implementation, and explicit space warning
missing from the existing ordinary-power operation.
