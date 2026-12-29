# Retrospective Evaluation of Performance-Theory Gaps in mibz2

This folder records the independent retrospective investigation of [`docs/journal/2026-12-29-performance-theory-gaps`](../2026-12-29-performance-theory-gaps/README.md), evaluating `02-implications-mibz2.md` and `forecast_shrink.py` against recovered primary forecasts, exact measured parents, valid i9 readbacks, workstation receipts (`origin/evidence`), and stopping histories across December 2026.

No production acceptance criteria, hardware queue entries, claims, dead-end records, or decoder source files were modified.

## Documents in This Folder

- [`technical-journal.md`](technical-journal.md) — Full technical journal: literature synthesis (Ho et al. 2000; Brynjarsdottir & O'Hagan 2014; Li & Xiong 2026; Poloczek, Wang & Frazier 2017; Hari et al. 2026), primary-source forensic audit of `forecast_shrink.py`, chronological and mechanism-family holdout benchmarks across 12 models with IID and clustered bootstrap CIs, atomic recipe-level causal-DAG queue replay, utilization audit, stopping-policy replay with counterexamples, and prospective protocol.
- [`for-louis.md`](for-louis.md) — Separate, plain-English practical explanation for Louis: what would change in practice under each proposal, concrete wins that naive rules would have killed, and an explicit evidence-backed verdict on what is and is not warranted right now.

## Reproducible Code, Data, and Independent Review

All datasets, pure-Python models (zero third-party dependencies), tests, generated reports, and the verbatim independent adversarial audit live in [`research/performance-theory-gaps/`](../../../research/performance-theory-gaps/):

- Audited data:
  - [`data/forecast_shrink_audit.tsv`](../../../research/performance-theory-gaps/data/forecast_shrink_audit.tsv)
  - [`data/forecast_readback_ledger.tsv`](../../../research/performance-theory-gaps/data/forecast_readback_ledger.tsv)
  - [`data/excluded_or_invalid_runs.tsv`](../../../research/performance-theory-gaps/data/excluded_or_invalid_runs.tsv)
  - [`data/stopping_trajectories.json`](../../../research/performance-theory-gaps/data/stopping_trajectories.json)
- Executable evaluation & tests:
  - [`verify_data.py`](../../../research/performance-theory-gaps/verify_data.py)
  - [`models.py`](../../../research/performance-theory-gaps/models.py)
  - [`evaluate.py`](../../../research/performance-theory-gaps/evaluate.py)
  - [`test_suite.py`](../../../research/performance-theory-gaps/test_suite.py)
- Generated outputs & adversarial audit:
  - [`results/eval_report.md`](../../../research/performance-theory-gaps/results/eval_report.md)
  - [`results/eval_summary.json`](../../../research/performance-theory-gaps/results/eval_summary.json)
  - [`INDEPENDENT_REVIEW.md`](../../../research/performance-theory-gaps/INDEPENDENT_REVIEW.md)

## Exact Reproduction Commands

```bash
python3 research/performance-theory-gaps/verify_data.py
python3 -m unittest research/performance-theory-gaps/test_suite.py -v
python3 research/performance-theory-gaps/evaluate.py
```

## Summary Verdict

| Proposal from `02-implications-mibz2.md` | Retrospective Verdict | Key Quantitative Result |
|---|---|---|
| Hard shrinkage (`0.40` new / `0.92` recombined) | **Reject as rule or gate** | Driven by a 9.6x CPU-as-wall unit error on `H2` and `#3800` leverage; worsens MAE vs `raw_forecast` on **all 5 holdouts** (`+0.47` to `+1.13 pp`) and kills `8/8` adopted-default wins under a 3% gate. |
| Calibrated discrepancy probabilities (`KOH Student-t`, `MISO GLS`) | **Advisory only (not a gate)** | Beats `class_base_rate` at the 3% gate (`BSS@3% = +0.53` Chrono Dec 21 & Walk-Forward; `+0.32` LOMO, both IID & clustered 95% CIs < 0), but does not beat `raw_forecast` on MAE or `class_base_rate` on sign (`0%`). |
| Queue ordering by EVI / Knowledge Gradient | **Not warranted now** | Under adopted-default utility, every forecast policy underperforms FIFO offline (`0.24–0.41` vs `0.4502`) because guardrail failures dominate high-forecast runs; under causal 24h/48h online windows, even the omniscient oracle ties FIFO (`0.4502`). 51.8% of Dec 12–29 i9 time is non-rankable release/recalibration overhead. |
| Automated no-progress / SOL stopping rules | **Not warranted now** | **0 of 16** policies save `>=20%` of active i9 minutes with 0 wins lost. Fixed patience `w=1..4` kills `frame-demand` (`-7.3%`) and `stream-shared` (`-21.7%`). `frontier/dead-ends.tsv` shows 67.7% of dead ends are already filtered before touching the i9. |
