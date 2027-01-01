# `v0.5.41` → 10 GB/s Fresh Whole-Output Investigation

Reproducible research package starting from exact released `v0.5.41` (`d2afe93ac314b7350304925b22dec60a4200f924`), targeting `10.0 GB/s` (`83.88 ms`) on fresh whole-output `decode_parallel` of `wikidata-x4.bz2` (838.8 MB) at 10 unrestricted threads on the physical Intel Core i9-10900K (up from `7.76 GB/s` / `108.05 ms`).

## Contents

- [`ledger.py`](ledger.py) & [`test_ledger.py`](test_ledger.py): Executable five-axis & per-stage resource ledger reconciled against published `v0.5.39..v0.5.41` i9 measurements (`frame-demand-i9` `uncore_imc`, `p-fused-z-0540-i9`, `0.5.41` History), `research/cost-map/results/`, and exact `v0.5.41` Cachegrind simulations (`data/v0541-cachegrind.json`), plus v2 post-`C4` calibration.
- [`storage_check.py`](storage_check.py): Formal storage-effect quantale verification (reusing `docs/journal/2026-12-29-storage-effects/{quantale_check,tour_plan}.py`) and CFAR `dstl 1` working-set projection (reusing `research/projectors/` with calibrated 10-core i9 `--partition-l3` and `i9-l3-curve.tsv`).
- [`FORECASTS.md`](FORECASTS.md): Frozen pre-implementation quantitative forecasts with 95% uncertainty intervals, preserved STOP/parked exclusions, and keep/kill gates (committed before any `src/` edits at `60e29a438`).
- [`RESULTS.md`](RESULTS.md): Measured Cachegrind (`2 MiB` vs `16 MiB` L3) and paired `D`/`J` VM screening results across `C1`, `C2`, `C3a` *(rejected)*, `C3b` *(rejected)*, and `C4`, forecast error reconciliation, and B5 safety audit.
- [`HANDOFF.md`](HANDOFF.md): Proportionality-based adoption recommendation, physical i9 qualification runbook, and post-`C4` roadmap for the remaining `16.94 ms` gap to 10 GB/s.
- [`results/code-review.md`](results/code-review.md): the review of C4's code before the i9 attempt, with its corrections.
- [`patches/`](patches/): Exact reproducible patches for every tested candidate (`c1`, `c2`, rejected `c3a`, rejected `c3b`, and winning `c4`).
- [`i9/`](i9/): Dry-validated cooperative physical i9 qualification package (`arms.py`, `child.sh`, `score.py`, `validate.py`, `machine_code.py`); its plan is `bench/cooperative/bench-v0541-c4-i9.json`.
- [`probe/`](probe/), [`bench_screen.py`](bench_screen.py), [`run_cachegrind.py`](run_cachegrind.py), [`data/`](data/): Standalone fresh-process measurement harness and raw JSON datasets.

## Quick Verification

```bash
python3 research/v0541-10gbs/ledger.py
python3 -m unittest -v research/v0541-10gbs/test_ledger.py
python3 research/v0541-10gbs/storage_check.py
python3 research/v0541-10gbs/i9/validate.py --dry
```
