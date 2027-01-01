---
description: "How accurately mibz2's performance models price the decoder: frozen prediction errors, work/wait/overlap projections, hardware stage counters, station accounting and live price provenance."
hide:
  - navigation
  - toc
---

# Performance model

<div id="perf-model-root" class="pm-root" data-src="../assets/performance-model.json" markdown="0">
<p class="pm-callout">Loading the build-generated performance model readout from
<a href="../assets/performance-model.json">performance-model.json</a>.
Without JavaScript, every generated figure and its source lineage appears in the summary below.</p>
</div>

## How this page is generated

This page is rendered from a single build-generated JSON file conforming to
[`perf-model-readout/v1`](../assets/data/performance-model-schema.json), produced by
`docs/scripts/performance_model.py` from versioned repository artifacts with no network calls.
The tables and charts are parsed from those artifacts. Scope descriptions, notes and snapshot
summaries are written in the script, from the records they cite.

The format keeps four invariants explicit:

- **Scope isolation:** every evaluation, projection, hardware counter table and station breakdown
  references a declared `scope_id` naming machine, corpus, route, workers/threads, build, placement
  and exact commit/trace identity. Incomparable CPU-ratio, wall-ratio, trace-count and VM timing
  results are never averaged into one leaderboard.
- **Unit separation:** relative change accuracy reports MAE in percentage points (`pp`); absolute
  timing accuracy reports MAE and RMSE in time units (`µs` or `ms`); PMU slots stay in slot
  percentages (`pmu_slot_pct`); station accounting residuals stay labelled as accounting residuals.
- **Validation class and oracle separation:** every model revision tags `frozen_prediction`,
  `held_out_evaluation`, `retrospective_replay`, `post_hoc_variant`, `calibration_fit`,
  `oracle_characterisation` or `measured_reference`. Ideal-parts oracle contrasts remain
  counterfactual opportunity, never predicted implementation cost or measured speedup.
- **The latest measured release comes first:** after a release its work is counted, and what it
  invalidated is measured again on the i9
  ([how](https://github.com/lmmx/mibz2/blob/master/research/cost-map/recalibration/README.md)). The page opens
  on the newest release measured this way. A release that has only been counted is labelled *not measured*, and
  older figures are kept under *Earlier model records*. The 17 prices registered by hand before that have all
  lapsed. The `plan.py` cost planner now uses the release's measured stages, and refuses to price a changed decoder.
- **Frozen is not measured:** a prediction without a measured time beside it has no error, and the page says so.
- **Live invalidation without fabricated coverage:** price provenance checks the actual git diff
  and `Cargo.toml` build configuration against `HEAD`. Rebuilding the documentation site never
  marks invalidated prices current, and unmeasured terms stay listed in `missing_coverage` rather
  than appearing as zero.

--8<-- "docs/generated/performance-model-summary.md"
