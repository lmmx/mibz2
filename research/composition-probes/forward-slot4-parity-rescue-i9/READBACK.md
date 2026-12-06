# Readback: physical i9 transfer of the Forward Slot4 route-parity rescue

## Attempt 1 (ready pin `ed523be4788e9b1ccb42374e09308ee2b9ce4257`, 4 December 2026)

**Frozen verdict: INVALID for both candidates** (REGISTRATION.md §5, first match): the
primary Wikidata 4-thread cell failed the A/A validity rule. Nothing below overrides it; the
readings are preserved for the registered variant (§7) and later work.

### Evidence

All four attempts ran on the owner's native cooperative runner, interleaving as the
lifecycle intends (text yielded after batch 0 to runs, pattern and Wikidata, then resumed).
Each archive's SHA-256 matches its `evidence.json` receipt; each archived `plan.json` equals
the pinned plan; every grid passed `verify_grid` (complete registered order, one output hash
per plan, which on text, runs and pattern includes the independent `libbzip2` arm); rustc
1.99.1; i9 regime 10 cores / 20 CPUs, `powersave` governor, turbo on, no quota.

| plan | attempt | evidence commit | archive SHA-256 | registration | batches | effort |
|---|---|---|---|---|---:|---:|
| `text` | `20261204T201632Z-ed523be4788e` | `e0c04ef55962` | `620178a2534fb69c6f89721c69790d087bbab7e163261f9e611afc18440004b6` | `740facbedc3de31c…` | 4 | 161 s |
| `wikidata` | `20261204T202308Z-ed523be4788e` | `4be7a7ce1695` | `9d6658ff69c5aa638098053b8d3578adcd315ec6203396032f30b2ec59ed6299` | `9b70d349373d874f…` | 3 | 165 s |
| `runs` | `20261204T201803Z-ed523be4788e` | `5f8f9e992355` | `8e1a09a57b178638ec9fed2cd357eaedfcb710fb1c68e249317e992c18bda6db` | `4be6068506e933e2…` | 2 | 87 s |
| `pattern` | `20261204T202018Z-ed523be4788e` | `e04f133ed5b1` | `d27caf30398316f4f335c4bbdd747799117ad0dfa8b8420ef49872bc99045036` | `11c7c1728aedde2d…` | 2 | 127 s |

Measurement effort 540 s of the 3900 s registered. `score.py` over the four extracted
bundles reproduces [results/attempt1-score.json](results/attempt1-score.json); every cell
is in [results/attempt1-cells.tsv](results/attempt1-cells.tsv).

### Cells (paired wall ratio against shipped `OpenCells`, 95% interval; median paired RSS ratio)

| cell | A/A | original (vetoed) | R1 `fs4-parity` | R2 `fs4-parity-floor` |
|---|---|---|---|---|
| text/1 (n=48) | 0.998 [0.989, 1.008] | **1.070** [1.060, 1.080] | **1.010** [1.001, 1.019] | 1.008 [0.998, 1.018] |
| text/4 | 1.002 [0.993, 1.011] | **1.051** [1.040, 1.061] | **1.011** [1.001, 1.023] | 1.008 [0.996, 1.020] |
| text/8 | 1.002 [0.993, 1.012] | **1.023** [1.015, 1.032] | 0.998 [0.990, 1.007] | 1.001 [0.991, 1.010] |
| wikidata/1 (n=30) | 1.003 [0.997, 1.009] | 0.903 [0.892, 0.913] | 0.901 [0.897, 0.906] | 0.901 [0.895, 0.907] |
| wikidata/4 | 1.023 [0.968, 1.082] **invalid** | 0.904 [0.869, 0.940] | 0.915 [0.879, 0.952] | 0.952 [0.899, 1.009] |
| wikidata/8 | 1.000 [0.976, 1.024] | 0.942 [0.916, 0.968] | 0.946 [0.918, 0.975] | 0.943 [0.919, 0.967] |
| wikidata/10 | 1.000 [0.972, 1.028] | 0.951 [0.922, 0.980] | 0.949 [0.922, 0.977] | 0.947 [0.918, 0.976] |
| runs/1 (n=24) | 1.004 [0.990, 1.018] | **1.052** [1.038, 1.067] | 1.002 [0.988, 1.017] | 1.001 [0.986, 1.016] |
| runs/4 | 1.003 [0.992, 1.014] | **1.034** [1.021, 1.046] | 1.002 [0.989, 1.015] | 0.998 [0.983, 1.014] |
| runs/8 | 1.002 [0.988, 1.016] | **1.044** [1.032, 1.057] | 1.000 [0.985, 1.015] | 1.005 [0.993, 1.017] |
| pattern/1 | 1.002 [0.985, 1.020] | 0.209 (RSS 0.590) | 0.983 [0.971, 0.995] | 0.206 (RSS 0.590) |
| pattern/4 | 1.003 [0.987, 1.019] | 0.335 (RSS 0.539) | 1.008 [0.990, 1.027] | 0.332 (RSS 0.545) |
| pattern/8 | 0.981 [0.963, 0.999] invalid | 0.358 (RSS 0.461) | 0.981 [0.966, 0.997] | 0.363 (RSS 0.461) |

Bold marks a lower bound above 1 (the registered harm condition). No candidate cell has a
median paired RSS ratio above 1.008 outside pattern, where R2 and the original cut RSS by
41–54%.

### What it shows (readings, not a verdict)

- **The harness reproduces the harm it set out to rescue.** The vetoed original costs text
  7.0/5.1/2.3% at 1/4/8 threads (the original screen measured 6.9/2.4/1.3/2.2% on its own
  driver) and runs 3.4–5.2%, every interval clear of 1.
- **The route-parity rescue removes most of it.** On runs both rescues are flat (points
  0.998–1.005). On text, R2's intervals all contain 1 (points +0.8%, +0.8%, +0.1%); R1 keeps a
  small residual at 1 and 4 threads whose lower bounds clear 1 by 0.1% (points +1.0%, +1.1%).
  Under §5 R1 would be STILL-HARMS on the original veto rule if the attempt were valid.
- **The Wikidata gain survives the rescue in every valid cell:** 9.9% at 1 thread and
  5.1–5.7% at 8 and 10 threads for both rescues, matching the original kernel's gains here
  and on the original screen (9.2/5.7/4.6% at 1/8/12).
- **Pattern separates the two rescues, as designed.** R2's `MinRecsFloor(1024)` keeps the
  original's 67–79% wall and 41–54% RSS reductions; R1 gates pattern out and is neutral.
- **The invalid cell is scheduling noise, not a shifted body.** At wikidata/4 the sorted
  walls are tight (shipped 79–86 ms, rescues 72–81 ms) with 1–4 outliers per arm at
  98–145 ms; the paired log statistic cannot absorb them at 30 rounds. Variant V1
  (REGISTRATION.md §7) re-measures exactly that cell and text at 1/4 threads with more rounds.

## Variant V1 (ready pin `0edc948c86a6c7da03a6b0db46f5d644872a9da3`, 5 December 2026)

Registered before its data (REGISTRATION.md §7). Both attempts ran on the native runner,
interleaved (07:32–07:50Z); digests match the receipts, archived plans equal the pinned
plans, `verify_grid` passed (one output hash per plan, libbzip2 included on text).

| plan | attempt | evidence commit | archive SHA-256 | registration | effort |
|---|---|---|---|---|---:|
| `wikidata4` | `20261205T073205Z-0edc948c86a6` | `dca56350ff83` | `507794d733ddd96bbeab4adeae3b950a48bc5ed501ef839206632d749385d09f` | `e14f2db763aa3e76…` | 235 s |
| `text14` | `20261205T073355Z-0edc948c86a6` | `250b9ef47f41` | `4d371ea6b846d2e4cb86eae612f875e2c706b043e2b1601eb053b9d942359a5f` | `bdf01dd6a773b18d…` | 412 s |

| cell | A/A | R1 `fs4-parity` | R2 `fs4-parity-floor` |
|---|---|---|---|
| wikidata/4 (n=120) | 1.013 [0.990, 1.036] valid | **0.939** [0.914, 0.964] | **0.922** [0.900, 0.945] |
| text/1 (n=150) | 1.005 [0.995, 1.015] valid | 1.009 [0.999, 1.019] | 1.002 [0.991, 1.013] |
| text/4 (n=150) | 1.002 [0.997, 1.008] valid | 1.007 [1.001, 1.013] harm | 1.004 [0.998, 1.010] |

RSS ratios 0.993–1.004. `score_v1.py` reproduces [results/v1-score.json](results/v1-score.json).

**Frozen §7 readings.** R2 (`R2_parity_pat`, the route-parity rescue with the
`MinRecsFloor(1024)` low-density gate): **TRANSFERS on the original screen's terms** —
no text harm at 1, 4 or 8 threads, runs flat, the Wikidata gain kept at every thread count
(9.9% at 1, 7.8% at 4, 5.7% at 8, 5.3% at 10), pattern 67–79% faster with 41–54% less RSS.
R1 (`R1_parity`): **TRANSFERS WITH A BOUNDED TEXT COST** — 0.7% at text/4 (interval
[1.001, 1.013], bounded below 2%), the same Wikidata gains, and no pattern gain.

The physical-transfer prerequisite that vetoed the original Forward Slot4 kernel is therefore
met by R2. This is not adoption: a production port remains an ordinary bounded assessment
with its own correctness, safety (B5 for any unsafe), C6 and adoption gates, and would carry
the 12-thread production shape and the records/random RSS guards that these plans did not
measure. Total physical effort 1187 s of the 7200 s ceiling.
