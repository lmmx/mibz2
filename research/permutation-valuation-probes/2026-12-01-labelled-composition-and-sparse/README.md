# Independent audit: labelled band composition and sparse coordinate adapters

From the repository root:

```sh
python3 research/permutation-valuation-probes/2026-12-01-labelled-composition-and-sparse/audit.py
```

To also verify pre-squash registration-before-implementation ancestry on the preserved producer branches:

```sh
git fetch --no-tags origin research/labelled-band-composition-20261201
git fetch --no-tags origin research/sparse-labelled-coordinate-contract
python3 research/permutation-valuation-probes/2026-12-01-labelled-composition-and-sparse/audit.py
```

The script reads immutable Git blobs directly at the trunk commits `e65e4e380a4bf117c83b12cee10cd318974b5b4e` and `12587e49021bb4550e947aad71bf5a3a915f3125`, re-executes both archived `check.py` blobs in temporary directories to confirm byte-for-byte SHA-256 identity with both archived `data/finite.json` files, checks the band-only no-row-enumeration invariant via AST inspection, and runs independent mathematical cross-checks (exact full-domain cut identity `B_raw = B_p + B_q - 1 - c` across all `149,828` `n = 1..4` pairs, binary-exponentiation parenthesisation on the rotation family `n = 2..32`, constructive tightness of `B_lift = B + 2(a - 1)` for `a = 2..6` with uniform labels, and 200 multibyte seeded sparse cases). `audit.txt` retains its deterministic output.

No timings, real-corpus consumer measurements, or decoder prices are produced here.
