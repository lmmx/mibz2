# Constructor pre-screen: Open's elimination at the width-1 residual margin

- **Date:** 2026-12-08. **Investigation:** `permutation-constructor-golf--residual-elimination-margin-price`,
  mechanism `width-one-strip-elimination-marginal-price`.
- **Kind:** counts plus a diagnostic VM timing of Open's own elimination at `LIMIT` 0, 1, 2, 3 and 16;
  no constructor variant, no catalogue row. **Disposition: CLOSED under the frozen rule.**
- **Frozen registration:** [`registration.md`](../../../research/permutation-constructor-probes/residual-elimination-margin-price/registration.md),
  commit `e3a01772`, before any data.
- **Record and raw evidence:** [`README.md`](../../../research/permutation-constructor-probes/residual-elimination-margin-price/README.md),
  `data/margin.tsv`, `data/summary.txt`, `data/env.txt`, `data/SHA256SUMS`.
- **Input:** `wikidata.bz2` SHA-256 `82f65ace…c29915` from `bench-data` `a0692452`, 233 Open blocks
  (held-out 116 counts reported separately).
- **Machine:** 4-vCPU KVM, Xeon @ 2.30 GHz, `rustc 1.99.1`, one pinned thread. Not the i9.

## Result

- Exact: 233/233 blocks × 5 arms byte-identical to `bwt::walk`, `LIMIT 0` and `1` included. Counts at
  `LIMIT 2`, `3` and `16` reproduce the pinned rauzy-census sweep exactly.
- Width-1 margin (`LIMIT 1 -> 0`): 10,851,516 codes removed for 13,033,082 added elimination steps
  (1.20 per strip); C+E +361.2 ms (613.5 -> 974.7). Construction price 37.75 ns per removed code
  against a walk saving of 4.57 ns: `X = 8.26` (frozen bar 2). Crediting the first pass and wiring
  too, the step would have to cost 9.1 ns to break even; it costs 36.7 ns.
- `LIMIT 2 -> 1` is worse (`X = 41.2`, C+E +209.3 ms); every margin below 16 loses (`X` 3.9–41).
- Full contraction (`LIMIT 0`, one retained row) costs 3.54× production C+E, Open's own complete
  construction sitting where the derived and top-3-gram complete constructors did (2.5–3.2×).

## What it means

Open's thin-run residual cannot be shortened by its own elimination: each width-1 strip takes
about 1.2 endpoint steps to save one walk visit that costs about an eighth of that. This answers the
`unknown` piecewise-pair-composition left for the elimination route. A residual route through
endpoint machinery needs a step about 4× cheaper; any separate pass still faces packed-pair-walk-l3's
~0.75 ns per row. Caveat: November research mirror of the kernel, one VM; production's A6b has since
been made cheaper, which moves the bar but by far less than 4×.
