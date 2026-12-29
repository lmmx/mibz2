# Primary-Cell Forecast Receipts and Pre-i9 Secondary-Workload Guardrail Screening

**Evidence basis:** `research/performance-theory-gaps-eval@04288cfa` (technical journal, audited forecast-readback ledger, `forecast_shrink_audit.tsv`, and stopping-trajectory replay).

**Scope & preserved invariants:** This workflow improvement adds two small, reusable, standard-library Python tools and one optional backwards-compatible registration validation hook. It does **not** shrink or alter forecast values, does **not** change `docs/team/PERFORMANCE-POLICY.md` acceptance criteria, does **not** alter `bench/workstation-queue.txt` FIFO/queue ordering or stopping rules, does **not** modify production decoder code (`src/`), and dispatches no experiments.

---

## 1. Machine-Readable Primary-Cell Forecast Receipts

**Files:** `frontier/tools/forecast_receipt.py`, optional hook in `frontier/tools/experiment_lifecycle.py` (with Podman/AB-validation snapshot coverage in `bench/await-submit.sh` and `bench/ab-validation-inputs.json`), tests in `tests/test_forecast_receipt.py`.

### Why the format is shaped this way

`research/performance-theory-gaps-eval@04288cfa` showed that:
1. Raw physical forecasts outperformed `0.40 / 0.92` shrinkage on point-estimate MAE across all holdouts (`2.65 pp` chronological MAE on homogeneous Wikidata x4 10T vs `3.65 pp` shrunk).
2. The single largest data error in `forecast_shrink.py` was a **9.6x CPU-vs-wall unit mistake** on `#3814 settle-v6` (`H2`): reading 10T aggregate `delta_cpu_x4_ms = -5.72 ms` as wall ms against `101.13 ms` (`0.943517`) instead of the true wall forecast `100.53 / 101.13 = 0.9941` (`-0.59%`).
3. Post-hoc scraping also risked **double-shrinking** forecasts that already embedded a planning scale (e.g., `#4111 H81` carrying 60% of raw Callgrind `U = 0.9647` to `0.979`) and mixing **test-retest repeats** (`S* confirm`) with new/recombined forecasts.
4. Existing registered recipes (`bench/cooperative/*.json` and `research/**/prediction.json`) used at least five incompatible ad-hoc JSON schemas with no machine-checked unit, pin, or pre-measurement chronology contract.

### Contract summary (`schema: 1`)

Each receipt freezes:
- **Exact pins (`pins`):** `roles` (40-hex SHAs matching `plan["roles"]`), `forecast_pin` (40-hex SHA matching `plan["forecast_pin"]` when set), `compiler` (matching `plan["compiler"]` when set), `build_profiles` (explicit feature lists and `rustflags`, e.g., `default` vs `jcc32`), `workloads` (safe repo-relative `path` + 64-hex `sha256`, every entry verified against `plan["measure"]["files"]`), and optional pinned `sources`.
- **Observation contract (`observation_contract`):** `workload`, `api`, `threads`, `placement`, `build_layout`, `candidate_arm`, `baseline_arm`, `clock_metric` (must be `"wall_time"`), `consumer` (`whole_output`, `ends`, `hash`, `sink`, `stream_read`, `kernel_state`), and `process_state` (`fresh`, `warm`, `repeat`).
- **Explicit-unit forecast (`forecast`):** `quantity = "wall_ratio"`, `unit = "ratio_cand_over_base_wall"`, unshrunk `value`, optional `range_lo`/`range_hi` (required + midpoint-checked when `value_type = "range_mid"`), `parent_wall_ms` + `parent_wall_unit = "wall_ms"`, optional `forecast_wall_ms`/`delta_wall_ms`/`delta_pct`, strictly separated `auxiliary_cpu` (`{delta_cpu_ms, unit: "aggregate_cpu_ms", threads}`), `op_class` (`new`, `recombined`, `repeat_same_arm`), `evidence_tier`, and explicit `model_adjustment` (`none` or `planning_scale` with `factor`, `raw_model_ratio`, `raw_model_unit`, verified within `0.0015`).
- **Pre-measurement chronology (`chronology`):** strict `YYYY-MM-DDTHH:MM:SSZ` `frozen_at_utc` (`< started.json["started_at"]`), optional `frozen_commit`, checked by `check_chronology()` against `origin/evidence` `started.json`:
  - Emits `registration_digest: "pass"` **only** when `plan` embeds `forecast_receipt == receipt` AND `registration_digest(plan) == started["registration"]` (historical plans without an embedded receipt report `"unbound_plan_only"` after verifying `validate_receipt(receipt, plan=plan)`).
  - Verifies git commit ancestry and committer timestamp against `started["pin"]`; reports `"unverified_shallow"` **only** when `git rev-parse --is-shallow-repository` is `true`, and fails closed in a full repository if a commit is absent.
- **Backwards-compatible lifecycle hook:** `experiment_lifecycle.validate_registration(plan)` validates an embedded `forecast_receipt` only when present; every existing historical plan in `bench/cooperative/*.json` remains valid with an unchanged `registration_digest`.

### Archived-recipe verification results

| Archived Recipe | Source | Verified Behavior |
|---|---|---|
| All historical `bench/cooperative/*.json` | `bench/cooperative/*.json` | 100% pass `experiment_lifecycle.validate_registration` unchanged |
| `bench-retained-rank-i9` | `bench/cooperative/bench-retained-rank-i9.json` | Extracts exact `0.962933` D / `0.968740` J (`repetitions = 4`); embeds cleanly into plan |
| `bench-width-queue-i9` | `bench/cooperative/bench-width-queue-i9.json` | Extracts exact `0.992238` D / `0.986778` J; embeds cleanly into plan |
| `bench-strip-constructor-lb64-i9` (`#4111`) | `bench/cooperative/bench-strip-constructor-lb64-i9.json` | Preserves `H81` `0.979 / 0.978` with explicit `planning_scale = 0.60` from Callgrind `U = 0.9647 / 0.9638`; rejects double-shrunk `0.9915`; verifies timestamp & plan digest (`unbound_plan_only`) against real `origin/evidence` `started.json` (`2026-12-26T22:59:26Z`) |
| `bench-factorial-v5-i9` | `bench/cooperative/bench-factorial-v5-i9.json` + `v5/prediction.json` | Extracts `arm15_RBSM` `0.9450` D / `0.9320` J and factor features cleanly |
| `bench-inmem-lifecycle-i9` | `bench/cooperative/bench-inmem-lifecycle-i9.json` | Extracts `wikidata_x4 10T ends` `0.996` with explicit `consumer = "ends"` |
| `bench-atlas-stack-i9` (`#3814`) | `research/explorations/atlas-hill-climb-2026-12-20/i9/prediction.json` | Extracts all 6 arm pairs × D/J (`H2` = `0.994067` D / `0.994027` J) with `delta_cpu_x4_ms = -5.72` isolated in `auxiliary_cpu`; **catches and rejects** corrupted `0.943517` (`CPU_AS_WALL_UNIT_MISMATCH`) even if `forecast_wall_ms` is omitted |
| `bench-retained-rank-stack-i9` (`#3812`) | `research/retained-rank-stack/i9/prediction.json` | Extracts exact `0.9622` D / `0.9598` J (`op_class = "recombined"`) |
| `bench-factorial-sstar-confirm-i9` | `research/composition-probes/factorial-stack-composition/confirm/prediction.json` | **Caught a real archived 0.55 pp discrepancy**: `jcc32` lists unpaired median `98.73 / 102.88 = 0.9597` beside paired geometric mean `pred_ratio = 0.9542` (`default` has a smaller `0.13 pp` gap `0.9579` vs `0.9592`); passes cleanly when only the authoritative paired ratio is pinned (`op_class = "repeat_same_arm"`) |

---

## 2. Cheap Pre-i9 Secondary-Workload Guardrail Screening

**Files:** `bench/guardrail_screen.py`, tests in `bench/test_guardrail_screen.py`.

### Design

- Runs the existing paired `examples/ab` harness across the 6 existing SHA-256-pinned guardrail corpora (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`, plus opt-in `--include-text-x8` for fallback-path work) at non-oversubscribed local threads (default `1, 2` on a 4-CPU VM; `12` paired rounds).
- **Hard vs advisory separation:**
  - `EXACTNESS_FAIL` (exit code 2): output hash mismatch, empty/missing hash, output byte-count mismatch, incomplete/unpaired rounds, or non-success termination — the only hard §1 failure.
  - `HIGH_RISK` (exit code 0, advisory): statistically resolved wall loss (`lo > 1.0`, requiring `n >= 2` paired observations) exceeding `PERFORMANCE-POLICY.md` §2's envelope (`> 1.05` on `text`/`text-x8`, `> 1.10` on secondary) **corroborated by resolved CPU increase (`cpu is not None and cpu.lo > 1.0`)**, or resolved peak RSS `> 1.10` and `> 64 MiB`.
  - `WATCH` (exit code 0, advisory): resolved wall loss in `(1.015, high_bar]`, wall-only spike above `high_bar` without CPU corroboration (VM scheduler jitter, `cpu is None`, or wakeup/lock stall), resolved CPU increase `> 1.03`, resolved peak RSS `> 1.10` (`<= 64 MiB`), or resolved **short-file** (`base_median_wall_ms <= 50 ms`) fixed wall overhead `>= +0.25 ms`.
  - `CLEAR` (exit code 0): no resolved regression above threshold; noisy cells whose 95% CI straddles `1.0` stay `CLEAR`.
- Explicitly emits `unmeasured_regimes` (e.g., `threads > 2` high-thread i9 L3/SMT/memory-bandwidth contention), corpus/commit pins, and a tamper-evident `guardrail_risk_summary` object compatible with `forecast_receipt.primary_cells[*].guardrail_risk`.

### Live 4-CPU VM empirical calibration (`target/release/examples/ab`, Rust 1.99.1)

1. **Initial oversubscribed A/A screen (`mibz2` vs `mibz2`, `1,4T`, 8 rounds, `10.65 s`):**
   - 11/12 cells were `CLEAR`, and 1 cell (`random` 4T) showed a spurious VM wall spike `1.1204 [1.0272, 1.2221]` while CPU stayed completely level (`1.0277 [0.9489, 1.1131]`).
   - This directly motivated requiring CPU corroboration for `HIGH_RISK` wall escalation (downgrading wall-only VM spikes to `WATCH`) and defaulting to non-oversubscribed `1,2T` at 12 rounds.
2. **Revised default A/A screen (`mibz2` vs `mibz2`, `1,2T`, 12 rounds, `15.04 s`):**
   - **12/12 cells `CLEAR` (`exactness_ok = True`, 0 false alarms).**
   - Measured 4-CPU VM sensitivity floor (95% CI half-width at 12 rounds):
     - **CPU time at 1T:** `±1.8%` (`random`) to `±4.6%` (`pattern`); `records` `±2.1%`, `text` `±3.5%`, `runs` `±3.6%`, `onebyte` `±4.5%`.
     - **Wall time at 1T–2T:** `±2.4%` (`random` 1T) to `±17%` (short/2T `runs`/`text`).
     - **Peak RSS:** within `±1.0%` (`±0.53 MiB`) on all 12 cells.
3. **Positive-control screen (`mibz2-scalar` vs `mibz2`, `1,4T`, 6 rounds, `9.45 s`):**
   - **6/6 corpora flagged** (`HIGH_RISK` on `text` 1T `2.22x` / 4T `1.46x`, `pattern` 1T `1.52x` / 4T `1.19x`, `random` 1T `1.24x` / 4T `1.27x`, `records` 1T `1.30x`, `onebyte` 1T `1.21x`, `runs` 4T `1.22x`; `WATCH` via CPU on `records` 4T, `runs` 1T, `onebyte` 4T even where wall CI was noisy).
   - `exactness_ok = True`, exit code `0` (strictly advisory).

### Retrospective detection vs. false-exclusion evaluation (16 archived cases)

#### A. Established winners (8 cases — 0 / 8 falsely excluded, 0 / 8 `HIGH_RISK`)

| Winner | Measured guardrail behavior on record | Screen tier | Excluded? |
|---|---|---|---:|
| `bench-frame-demand-i9` (0.5.40, `-7.3%` x4) | `records` `1.0127 [1.002, 1.023]` (`+0.18 ms`), `runs` `1.016 [0.991, 1.042]` | `CLEAR` | No |
| `H81` (`bench-strip-constructor-lb64-i9`, 0.5.39) | All 6 guards `0.993–1.005` | `CLEAR` | No |
| `bench-scanner-input-window-i9` (0.5.38) | VM `text` 2T `1.008 [1.002, 1.013]` (`+0.13 ms`); i9 640r `1.0015` | `CLEAR` | No |
| `bench-retained-rank-stack-i9` (`#3812`) | `text` 1T `1.0127 [1.002, 1.024]` (`171.15 ms` base, `+2.17 ms`, inside 1.5% envelope) | `CLEAR` | No |
| `S*` (`bench-factorial-sstar-confirm-i9`, 0.5.35) | Worst measured cell `default:runs_10t` `1.0156 [0.9866, 1.0454]`; `records_10t` `0.9787` | `CLEAR` | No |
| `bench-settled-front-ranks-adopt-i9` (0.5.38) | Secondary guards neutral | `CLEAR` | No |
| `bench-front-ranks-adopt-i9` (0.5.37) | `records` jcc32 `1.026 [1.005, 1.049]`; CI EPYC 9V45 `random` 2T `1.065 [1.042, 1.089]` | `WATCH` (advisory) | No |
| `bench-stream-shared-i9` (`#3923`, `ACCEPT`) | Short `text` `1.015–1.035` (`+0.21–0.71 ms`); VM `/proc` `+0.27 ms` | `WATCH` (advisory) | No |

#### B. Guardrail-blocked / delayed runs (8 cases, `379.9` active i9 min)

Distinguishing **default `~15 s` `1,2T` 12-round screening** from **targeted local VM invocations** (passing the candidate's active `--threads`, `--include-text-x8`, or higher `--rounds` for startup-overhead checks):

| Blocked / Delayed Run | i9 min | Failing guardrail(s) | Default `1,2T` (12r) | Targeted Local VM Screen |
|---|---:|---|---|---|
| `bench-forward-fallback-adopt-i9` | 26.10 | `pattern` 1T `1.284`; `text-x8` 1T `1.052` | **Detectable (`HIGH_RISK` on `pattern` 1T)** | Same (`text-x8` 1T was a VM-vs-i9 L3 sign inversion: `0.95` VM vs `1.052` i9) |
| `bench-decode-parallel-low-thread-i9` | 46.32 | `runs` 1T `1.076` (`+0.16 ms`), `text` 3T `1.028`, 5T `1.046` | **Marginal (`WATCH` via 1T CPU if `runs` 1T CPU > 1.04; wall within ±17% 12r jitter)** | **Detectable (`WATCH`)** with `--threads 1,3 --rounds 40` on `runs`/`text` (5T unmeasured on 4-CPU VM) |
| `bench-stream-source-pool-i9` (v1) | 24.22 | `text-x8` `1.343`, `pattern` `1.310` (active at ≥4/6/10T) | Not active at `1,2T` | **Detectable (`HIGH_RISK`)** with `--threads 4,10 --include-text-x8` (large algorithmic fallback slowdown) |
| `bench-stream-pool-gate-i9` | 41.15 | `text-x8` `1.178`, `pattern` `1.128` (10T) | Not active at `1,2T` | **Detectable (`HIGH_RISK`)** with `--threads 10 --include-text-x8` |
| `bench-stream-placement-i9` | 93.03 | Short `text` `1.046` (`+0.91 ms`) at 8T/10T (inactive at 2T) | Not active at `1,2T` | **Detectable (`WATCH`)** with `--threads 10 --rounds 500 --corpora text` (already reproduced `+1.04 ms [+0.52, +1.52]` on 4-CPU VM) |
| `bench-fallback-crossover-i9` | 58.83 | `pattern` 3T `1.050`, `text-x8` 3T `1.034` / 4T `1.032` | Not active at `1,2T` | **Conditional (`WATCH`)** with `--threads 3,4 --include-text-x8` (3-block CPU cost visible; 4-block straggler cache timing may differ on i9) |
| `bench-stream-dispatch-i9` | 78.12 | `text-x8` 8T `1.102`, 16T `1.097` (identical instructions, cycle jump) | **Blind spot** | **Blind spot** — high-T shared-core scheduler/cache cliff; flagged in `unmeasured_regimes` |
| `bench-frame-pool-i9` (v1 eager slab) | 12.15 | `records` `1.0154` (`+0.23 ms`), `onebyte` `1.029` (`+0.09 ms`) | **Blind spot** | **Blind spot** — sub-2% margin within 4-CPU VM jitter and only `0.27 pp` from winning `frame-demand` (`1.0127`) |

**Honest takeaway:**
- On a **default `~15 s` `1,2T` 12-round screen**, the reliable detections are §1 exactness defects, large 1T/2T algorithmic or CPU-corroborated regressions (`>= 5–10%`, such as `forward-fallback` `pattern` 1T `+28.4%` or `mibz2-scalar` `+19–122%`), and RSS blowups — with **0/8 established winners falsely excluded**.
- For routes gated to higher thread counts (`stream-source-pool`, `stream-pool-gate`, `stream-placement`, `fallback-crossover`), authors **must pass the active `--threads` (and `--include-text-x8` / higher `--rounds` for short-file startup overheads)** to exercise the changed route locally; when targeted to the active route, local VM screening covers **5 of 8 blocked runs (`230.8 / 379.9` i9 min, 61%)** plus 1 conditional crossover case (`58.8` min), while **2 of 8 (`90.3` min, 24%)** remain genuine high-thread or sub-2% VM blind spots that only the i9 breadth run can decide.

---

## 3. Independent Adversarial Review & Resolution

A fresh independent reviewer audited all added/changed files against primary archived sources (`04288cfa`, `bench/cooperative/*.json`, `research/**/prediction.json`, `frontier/deltas/*readback.md`, `origin/evidence`), Podman/AB-validation boundaries, and edge-case inputs. Every Critical, Major, and Minor finding was resolved and covered by regression tests:
- **C1 (Podman & AB recipe validation boundary):** Added `frontier/tools/forecast_receipt.py` to `bench/await-submit.sh` (Podman runner snapshot) and `bench/ab-validation-inputs.json` (`"shared"`), verified with `ab_recipe_ci.uncovered_reads == []`.
- **C2 (Chronology binding & shallow-clone honesty):** Bound `registration_digest: "pass"` strictly to `plan.get("forecast_receipt") == receipt` (emitting `"unbound_plan_only"` for historical plans without embedded receipts), validated `isinstance(receipt, dict)`, and required `git rev-parse --is-shallow-repository == true` before reporting `"unverified_shallow"` (failing closed in full repos on nonexistent SHAs).
- **C3 (Guardrail exactness bypasses):** Closed empty-hash, missing-`out`, unpaired-failure, duplicate-round, and `cand_arm == base_arm` aliasing bypasses in `assess_records()`.
- **C4 (`paired_ratio_ci` `n == 1` & non-finite inputs):** Rejected negative/`NaN`/`inf` inputs and returned `None` for `n < 2` rather than fabricating a zero-width CI.
- **M1–M3:** Hardened `_validate_against_plan` against malformed types, closed the dummy-workload bypass, added `compiler`/`forecast_pin`/`sources` cross-checks, gated `FIXED_MS_WATCH` on short files (`<= 50 ms`), and required `cpu is not None and cpu["lo"] > 1.0` for `HIGH_RISK` corroboration.
- **M4–M5 & m1–m3:** Separated default `1,2T` vs targeted multi-T/high-round VM detectability in this journal, added `bench-stream-pool-gate-i9`, aligned all test fixtures to measured readbacks, made `screen_digest` tamper-evident over `guardrail_risk_summary`, kept offline `score` host-neutral, made extractor paths repo-relative, tightened `ADJUSTMENT_TOL` to `0.0015`, and wired both test suites into `.github/workflows/frontier.yml`.
