# Cost map: per-block counts times machine prices

`plan.py` prices a candidate as **counts x i9 prices**, stage by stage, under one shared model
with deterministic per-block routing and the composition-overlap term (alpha 0.1641, #3799).
`../lean-bwt/LeanBwt/Cost.lean` defines the counts; it holds no prices.
Guardrail policy is unchanged: paper pricing may kill a candidate only on Wikidata
([PERFORMANCE-POLICY.md](../../docs/team/PERFORMANCE-POLICY.md)).

**After a release**, [`recalibration/`](recalibration/README.md) finds which prices, counts and stage
timings lapsed, and measures only those again. Its results are in [`calibrations/`](calibrations/), one
folder a release. The profiles below are the earlier, hand-assembled ones that `plan.py` still prices with.

## Release profiles: which prices apply to which decoder

| profile | decoder | stage prices | use it for |
|---|---|---|---|
| `0.5.33` | 3271d52f | stage-counters-i9, as measured | reproducing records made before 23 December 2026 |
| `0.5.35` | de62367f | the same, plus the corrections below | pricing a change to the shipped decoder |

`plan.py predict` defaults to `0.5.35` (to `0.5.33` with `--build jcc32`, which has no overlay).
`atlas-rank` and the Python `CostPlanner()` default to `0.5.33` so committed scripts reproduce,
and say so on stderr: **new scripts pass `release="0.5.35"` or `--release 0.5.35`**. `prices`,
`headroom`, `validate` and `validate-corpora` are records of the historical profile.

What `0.5.35` changes, and how well each term is known (`results/release-prices.json`, built
from held evidence by `calibrate_release.py`):

| term | 0.5.33 | 0.5.35 | status |
|---|---|---|---|
| `decode_parallel` wall anchor | 193.92 ms, output freed inside the timer | 149.79 ms, the call only | measured (same runs) |
| `parallel_in_memory` stages | spliced from two other routes, tail 1.04 | measured on the route (par-fused-i9, a build before 0.5.34), tail 0.998 | measured, predates V6b and the 0.5.35 kernels |
| `BzReader::parallel(10)` workers | 8 | 6 (#3873) | measured cell; per-thread prices at 6 workers not measured |
| long-word visit (scales `long_spells`) | 15.7 ns inside fixed weights 0.40 / 0.31 | 8.685 ns (1T); 9.43 ns (10T) | 1T measured (#3877); 10T clock-scaled |
| first touch of fresh output | rides on rows (`m`) | rides on output bytes (37% of `spelling` on `decode_parallel`) | 1T decoder-derived page price drives the model; the matched 4 KiB decode-paced measurement (#3906) sits beside it as `first_touch_matched`, descriptive and unfitted: see below |
| wiring price | 0.453 ns/row | 0.294 ns/row, interval up to 0.453 | **provisional: a paper estimate**, never measured per stage on the i9 |
| wiring per band | implied by a 0.36/0.64 split: 8.0 ns (1T), 9.3 (fused), 15.8 (`decode_parallel`) | 3.76 ns (`--band-ns`, range 3.5 to 8.1) | provisional: VM marginal |

Everything else keeps its 0.5.33-era measurement. Where a shipped kernel postdates it, the
price is **stale**: `predict` prints `STALE PRICE <stage>` when a candidate changes such a stage.
A stale price ranks ideas; it does not establish the size of a saving. `predict` also prints a
`CAVEAT` where a saving rests on something no flag covers (the streaming stations, and the
unexplained part of `spelling` on `decode_parallel`).

Named `--impl` ratios are all relative to kernels 0.5.35 no longer ships, so the `0.5.35`
profile refuses them.

**First touch is recorded as parts, not one coefficient** (`first_touch_matched` in
`results/release-prices.json`; #3906, matched i9 run at 4ec4a8a9d54f, 4 KiB pages, THP off,
decode-paced writers, Wikidata x1 block lengths x4). One worker, 5.29 GHz: 3,725 kernel cycles
per fresh page plus a copy of 1,013 (1,379 on a populated page). Ten workers, 4.90 GHz: 4,270
and 1,053 (2,133 populated; the populated baseline pays read-for-ownership, 8.0 against 5.2 KiB of
DRAM traffic per page). Co-running increment of a fresh page: +12% cycles, **2.4 to 3.2 ms** of
ten-way wall depending on the populated baseline (the rule's E of -0.5 ms hides most of it).
First touch on the critical path of the call is 12.5 ms (8.7% of 143.6 ms); a **49 ms-CPU
residual** of kernel cycles above faults times the micro's kappa (4.9 ms of wall) is unnamed
(no kernel profile: `kptr_restrict` 1). The model's first-touch term is unchanged and no
coefficient was fitted; nothing here is a universal floor. The 1T decoder-derived 3,049 kernel
cycles is 13% below the micro's W=1 kappa (3,511 unpaced) for a cause not measured. Eight-worker
in-situ call (189.7 ms against 135.9 ms at ten) is descriptive only.

**The long-word coefficients are fits, not prices.** 14.1 ns (10T) and 15.2 ns (1T), and the
15.67 ns of the three-term fit, came from regressions at a pre-P6 pin with a rows term correlated
0.863 with the long count. `results/i9-prices.json` keeps them for reproduction
(`atlas_primitives.word_copy_long_exit` holds 14.11 and 15.67). The gap to 8.5 to 8.8 ns is
unattributed.

## Bands

`bands` counts `elim_seal` pushes: node starts (3,502.6 a block) plus bucket splits (50.5),
**3,553.04 a block** on the 233 Wikidata Open blocks, matching the production seal on all of them.
The 4,876 of the psi-closure replica buckets by F byte and merges literal continuations; it is
not this count.

## Invalidation

`price-provenance.json` records, for each price, the pin it was measured at, the last commit at
which it was checked to apply (`valid_at`), and the source files it depends on. A change of
default features, dependencies or build profile in `Cargo.toml` invalidates every price. The
file lists are the paths known to matter, not a proof.

```bash
python3 research/cost-map/plan.py provenance              # against HEAD
python3 research/cost-map/plan.py provenance --ref v0.5.36
```

After a release, or a change to a listed file: `INVALIDATED` on a `current` price means inspect
the diff. If it cannot move the price (comments, tests, other architectures), advance `valid_at`;
otherwise mark it `stale` and add its stage to `CostPlanner.stale_stages`. A new measurement gets
a new record. Do not edit an old profile's numbers: add a profile.

## Checks

```bash
python3 research/cost-map/plan.py boundaries              # both profiles against measured walls
python3 research/cost-map/calibrate_release.py --check    # needs origin/evidence
cd research/cost-map && python3 -m pytest -q test_plan.py test_release_profiles.py test_non_open_router.py
python3 test_plan_overlap.py
python3 lean_verify.py                                    # needs the Lean toolchain
```
