# Registration: is `wf1`'s baseline-build penalty its software popcount, and does a popcount-free rank remove it?

Frozen on 8 December 2026 on `origin/master` `bdd9a45592972a8ab0465342adc2519ba5fc3b86`, before any
build or timing of the new arm. Investigation
`permutation-constructor-golf--wavefront-rank-popcnt-dispatch` (mechanism
`wavefront-rank-popcnt-dispatch`).

## Prior attempt and what changed

- Closest prior attempt: `wavefront-factored-column-constructor` (receipt
  `frontier/atlas/constructors/2026-12-07-wavefront-factored-column-constructor.md`, i9 STOP). On the
  i9, `wf1/v4d` was 1.143–1.144 with baseline x86-64 codegen (0/7 paired lower) and 0.970–0.971 with
  `-C target-cpu=native` (7/7). Its record says the baseline build "lacks `POPCNT` in the rank
  lookups, which accounts for the gap between the builds", and names popcount-free rank as the
  residual lever. That attribution was **asserted, not measured**: native also enables BMI1/2, AVX2,
  `tzcnt` and `lzcnt` everywhere in the crate.
- Production practice for the same problem: the 16 November stop walk dispatches the CPU's popcount
  at run time (`docs/journal/2026-11-16-lazy-stop-walk.md`, item 6). Runtime dispatch needs `unsafe`
  (`#[target_feature]` called from a non-feature context), which would bring B5; this probe
  forbids `unsafe` and instead tests the attribution with a build flag and a safe popcount-free rank.
- What is new: a measured attribution (one target feature added to baseline) and a safe
  popcount-free `Rank::idx` (per-byte cumulative counts in a `u64` per 64-row word plus a 2 KiB
  in-byte table, `--features bytecum`). Everything else in the crate is the frozen `wf1` code,
  copied at `bdd9a455` from `wavefront-factored-column-constructor/` with only the crate name changed.

## Builds (one crate, five binaries, `rustc 1.99.1`, `--locked`)

| id | features | `RUSTFLAGS` |
|---|---|---|
| `A_base` | none | none (baseline x86-64) |
| `B_popcnt` | none | `-C target-feature=+popcnt` |
| `C_native` | none | `-C target-cpu=native` |
| `D_bytecum` | `bytecum` | none |
| `E_bytecum_native` | `bytecum` | `-C target-cpu=native` |

## Exactness (before any timing; else no timing)

- `cargo test --release` passes with and without `bytecum` (includes the new exhaustive rank test).
- `exactwf` on every binary: 15/15 fixtures, guard decisions and 233/233 Wikidata byte-exact, as in
  the frozen `wf1` gate.

## Timing

`benchwf` on the 116 held-out Wikidata blocks (`wikidata.bz2` SHA-256 `82f65ace…c29915`), 7 repeats,
`WARM` and `EVICT64`, pinned with `taskset -c 2`, the five binaries run one after another in the
order A, B, C, D, E. Machine: this session's cloud VM (Intel Xeon @ 2.10 GHz, 4 vCPU, `popcnt`,
`bmi2`, `avx2` present). Cell validity: `ctrl_open_fwd_4lane` spread (max/min over repeats) ≤ 1.25,
as in the prior registration.

The statistic is the median over repeats of `wf1_wavefront_fused` `C+E` ms in each binary and regime.
`v4d_endpoint_direct7` and `ctrl_open_fwd_4lane` run in every binary as controls (`bytecum` does not
touch them).

## Decision rules (frozen)

- **R1, attribution.** Gap `G = wf1(A) − wf1(C)`. Popcount accounts for the gap in a regime if
  `wf1(A) − wf1(B) ≥ 0.5 G` and `G > 0` beyond the control drift (`G` larger than twice the
  absolute change of `ctrl_open_fwd_4lane` median between A and C). `G ≤` that bound: **NO GAP ON
  THIS MACHINE** and R2 is read as diagnostic only.
- **R2, candidate.** `bytecum` PASSES in a regime if `wf1(D) ≤ 0.97 wf1(A)` with at least 5/7 paired
  repeats lower, and `wf1(E) ≤ 1.02 wf1(C)` (no native regression beyond 2%). PASS needs both valid
  regimes. Otherwise STOP.
- **Scope.** A VM verdict. The prior receipt found container `wf1/v4d` ratios misleading for this
  latency-bound route, so no `wf1/v4d` record claim is made from these cells. R2 PASS would justify a
  later i9 row under a separately acquired queue action; this investigation queues nothing.
- **Gap.** This moves 0 ms of decoder-composition lead 0's 16 ms gap: the derived-column
  constructor is about 2× four-lane Open and is not in the decoder.

## Budget

One build of each binary, one `exactwf` per binary, one 7-repeat `benchwf` per binary; at most
2 hours of VM time. No rerun of a valid cell to change a verdict.
