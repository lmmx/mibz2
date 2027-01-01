# Cost map and predictive planner

The default `plan.py predict` and `prices` use the measured **v0.5.42 default-feature
i9-10900K stage account**. Its eight published holdouts all ran slower than
predicted (−9.02% signed bias, 20.59% worst absolute error). See the
[price audit, cost ranking, frozen forecasts and workstation handoff](demand/README.md)
before interpreting a sensitivity as a wall saving. All 17 older prices are
invalidated on this source. No candidate qualifies from this model.

Run here, with a clean decoder and build inputs matching the published tag.

```sh
python3 plan.py audit
python3 plan.py prices
python3 plan.py screen
python3 plan.py predict --all-modes --input c02
python3 plan.py predict --mode whole --price-delta spelling=-10% --json
python3 plan.py predict --mode memory --delta m=-10% --verbose
python3 plan.py predict --mode whole --bz2 wikidata.bz2
# For repeated analyses, retain the TSV only if the counter succeeds.
rustc +1.99.1 -O recalibration/counts.rs -o /tmp/mibz2-counts
/tmp/mibz2-counts wikidata.bz2 > /tmp/work.tsv && \
python3 plan.py predict --mode one --work-tsv /tmp/work.tsv --compressed-bytes "$(wc -c < wikidata.bz2)"
```

`--delta` changes a proxy count wherever charged. `--price-delta` scales a
stage's user time. The kernel component stays per output byte. Neither switch
predicts changes in routing or parallelism. New files require full CRC-checked
counts and a similar workload. Prefer `--bz2` for a new input. It verifies
the decoded length with Python bz2 and rejects a failing Rust counter.
`--work-tsv` accepts externally supplied counts without proof of completion. The Python entry point is
`release_account.Account().predict(route, counts)`. A changed source or
calibration requires review and a new pin. Publishing a new
[recalibration](recalibration/README.md) does not opt it into the planner.

## Historical profiles

The rest of this document describes the earlier per-block model, including its
composition adjustment (#3799). Add `--release 0.5.35` to historical prediction
examples unless reproducing 0.5.33. `CostPlanner()` and `atlas-rank` keep the
0.5.33 default for reproducibility and warn. `headroom`, `validate` and
`validate-corpora` are historical. Policy on paper pricing remains
[Wikidata only](../../docs/team/PERFORMANCE-POLICY.md).

| profile | decoder | scope |
|---|---|---|
| 0.5.33 | 3271d52f | historical stage counters |
| 0.5.35 | de62367f | retrospective overlay on 0.5.33 |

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
