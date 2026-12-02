# Exact local repair after exchanging two successors

`repair.py` supplies the conditional reference operation described by the
[receipt](../../../frontier/atlas/products/2026-12-02-return-edge-swap.md).
`check.py` supplies independent dense fixtures and traversal, not a constructor
used inside the operation.

Run from the repository root:

```sh
python3 research/permutation-product-probes/return-edge-swap/check.py --check
```

The public operation `repair(records, x, y)` returns a dictionary of at most two
changed records and an optional detached-cycle record. It leaves inputs intact.
Caller premises: genuine permutation, exact old first-return map with every old
cycle covered, well-formed word DAGs, and true original-row location witnesses.
Cheap local checks are not a proof of those global semantic facts.

`run`, `cat`, and iterative `split` retain original-step counts separately from
byte lengths. Homogeneous source-word runs can be cut without expansion. A
same-segment swap can create a cycle with no old anchor; its returned start is
the one extra anchor sufficient to recover full coverage. The operation does
not mutate the caller's anchor set or silently add that anchor.

The 2^60-step fixture is an implicit rotation with repeated source words, checked
analytically; no array of 2^60 rows or bytes is constructed. Other row/byte
materialisation is exclusively finite validation. No timing or decoder adoption
claim. The frozen budget and amendments are in `INVESTIGATION.md`; source hashes,
deterministic results and validation resource observations are in `data/`.

`data/finite-initial.json` preserves the first successful checker result.
`data/check-initial.diff` reconstructs that initial checker from the final one;
its SHA-256 is in the manifest. The final run adds the explicit fully covered
location-information counterexample, with no changes to the repair operation
or previously checked counts.
