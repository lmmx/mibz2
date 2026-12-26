# Minimal Admissible Physical Experiment (`smt-sibling-pairing-interference`)

Status: **DRAFT PROPOSAL — NOT QUEUED, NOT DISPATCHED, NO PRODUCTION DISPATCH.**

Scope: Distinct **14–20 logical-thread** fresh `decode_parallel` frontier on `i9-10900K` (10C/20T, 256 KiB shared L1/L2 per core pair, 20 MiB shared L3). Does **not** conflate with the primary 10-worker `83.88 ms` objective, `idle-smt-finish`, `smt-finish-backpressure`, or any held mechanism.

## 1. Fresh `v0.5.38` Bare-Metal Anchor (`origin/evidence 042915f95`)

From `ten-worker-memory-traffic/run-20261226T191212Z` (`default x4 10T`, `n=96` fresh processes):

| Metric | Value | Relevance to SMT pairing |
|---|---:|---|
| `call_ms` (median) | **127.09 ms** | Baseline to beat (`-5%` bar = `120.74 ms`) |
| `user_ms` / `sys_ms` | **961.2 / 255.6 ms** (`21.0%` sys) | `~56%` of `Finish` is kernel (`clear_page_erms` + page faults) |
| `busy` cores | **9.57** | `~4.85 ms` outside worker loop (`magic_scan` + teardown) |
| Effective clock | **4.899 GHz** | Extra core-ms risk turbo droop (`~4–6%` clock tax) |
| `IPC` | **1.69** | Large issue-width headroom for SMT overlap |
| `stall_mem` / `stall_l1d` / `rs_sb` | **24.3% / 15.7% / 9.6%** | High memory-stall overlap risk between `chase`/`wiring` and `spelling`/`clear_page_erms` |
| `llc_ref` / `llc_miss` / DRAM | **271.9M / 52.3M / 3.254 GB** | `19.2%` L3 miss rate; extra `Program+tape` transfers hit L3/DRAM |
| `minor-faults` / `maxrss` | **219,041 / 902.4 MiB** | `1.17 us/page` kernel fault cost |
| `distinct` 10T (`n=24`) | **631.16 ms** (`12.4%` sys) | `~80:20` Plan:Finish — strictest guard corpus |
| `runs` 10T (`n=48`) | **18.06 ms** (`59.0%` sys) | Kernel-fault-dominated guard corpus |

Note: `A2` (separate page tape, `#4109`) returned **STOP** in the same run (`1.0044 [1.0019, 1.0069]`, `+151.0 MB` DRAM), confirming cold separate buffer allocations hurt L3/DRAM traffic.

## 2. Minimal 6-Arm Identifiable Matrix (12 paired rotated rounds, `default` build)

Instead of a bloated sweep across every `(F, mode, window, recycle)` combination, **6 arms** uniquely identify every unknown physical parameter (`alpha_pp`, `alpha_pf`, `beta_fp`, `c_xfer`, `W_open`, `E_pair`) on `wikidata-x4` (fresh output, exact SHA-256 parity):

| Arm | Threads | Placement (i9 CPUs `0..9` phys, `10..19` SMT siblings) | Window (`bound_assigned=true`) | Parameter identified |
|---|---:|---|---|---|
| **A0 `base_10`** | 10 | Unrestricted `all` (shipped `v0.5.38` direct route) | `40` (unbounded assigned) | Control (`127.09 ms`) |
| **A1 `unpinned_10P_6F`** | 16 | Unpinned OS CFS (`all`) | `40` | Measures real `P_pp` & `alpha_pp` penalty via `sched_getcpu()` |
| **A2 `role_pin_10P_6F`** | 16 | `P` on `0..9`, `F` on `10..15`, `GlobalFifo` | `40` | Removes `alpha_pp`, leaves 4 cores SMT-free, `~91%` cross-core |
| **A3 `paired_10P_6F_W40`** | 16 | `P` on `0..9`, `F_j` on `10+j` (`j=0..5`), `SiblingPaired` | `40` | **A3 − A2** isolates pure `c_xfer` (cross-core `91% → 54%`) |
| **A4 `paired_10P_6F_W74`** | 16 | Same as A3 | `74` (`~40` Open blocks) | **A4 − A3** tests tiny-block window waste (`-6.8 ms` sim) vs L3 pressure (`13.5 MiB`) |
| **A5 `paired_10P_10F_W40`** | 20 | `P` on `0..9`, `F_j` on `10+j` (`j=0..9`), `SiblingPaired` | `40` | Directly measures full-SMT `alpha_pf`, `beta_fp`, `E_pair`, and turbo droop |

**Guard subset (6 paired rounds, only if A3, A4, or A5 clears `-3%` on `wikidata-x4`):**
- `distinct` (10T `A0` vs winning arm) — strictest `80:20` Plan:Finish guard (`E_pair >= 1.21` needed for `-5%`!)
- `text`, `random`, `runs` (10T `A0` vs winning arm) — verify exact parity and no guard upper 95% CI `> 1.02`

**Estimated machine budget:** 6 arms × 12 fresh processes × ~0.25 s (+ overhead/warmup) + IMC/perf pass + optional 4 guards × 6 rounds ≈ **10–15 minutes total** (well inside a single bounded cooperative slot). Do **not** include `wave(K)`, `two_phase`, or extra `OpenCells` (`#3296`).

## 3. Required Per-Run Telemetry (No Extra Guesswork)

For every timed child process:
- `call_ms`, `user_us`, `sys_us`, `minflt`, `majflt`, `maxrss_kb`, exact `fnv64` / SHA-256
- `HandoffStats`: `same_owner_finishes`, `stolen_finishes`, `open_same_owner`, `open_stolen`, `inline_tiny_finishes`, `elastic_finishes`, `epochs`, `peak_pending_blocks`, `peak_pending_bytes`, `peak_pre_cap_bytes`
- Per-role CPU time and `sched_getcpu()` distribution histogram (`Plan` vs `Finish` — verifies zero `Plan+Plan` co-location in A2–A5 and quantifies real `Plan+Plan` rate in A1!)
- Hardware counters (`perf_event_open` groups matching `run-20261226T191212Z`): `cycles`, `cycles:u`, `cycles:k`, `instructions`, effective GHz, `l2rq_miss`, `l2rq_rfo_miss`, `llc_ref`, `llc_miss`, `stall_mem`, `stall_l1d`, `rs_sb`, IMC GB read/written

## 4. Parameter Extraction & Exact Falsification Rule

From measured medians (`A0..A5`), compute directly (without curve fitting):
1. **Effective Plan slowdown (full SMT, A5 vs A0):** `alpha_eff_20 = (T_plan_core_ms_A5 / T_plan_core_ms_A0)` (adjusted for measured clock ratio `f_A0 / f_A5` to separate microarchitectural SMT contention from turbo droop!).
2. **Effective Finish slowdown (A5 vs A0):** `beta_eff_20 = (T_finish_core_ms_A5 / T_finish_core_ms_A0) * (f_A5 / f_A0)`.
3. **Measured SMT pair efficiency:** `E_pair_meas = 1 / alpha_eff_20 + 1 / beta_eff_20`.
4. **Pure sibling pairing value:** `Δ_pair = A3 − A2` (paired geometric-mean ratio and 95% t-interval).
5. **Effective extra compute vs wall speedup:** report BOTH `wall_ratio` AND `(user_ms + sys_ms) / (user_ms_A0 + sys_ms_A0)` so power/thermal cost is never hidden behind wall time.

**Frozen Decision Rule:**
- **FALSIFIED / STOP (entire zero-`Decoder` SMT Finish class):** `E_pair_meas <= 1.05` (or symmetric `alpha_eff >= 1.90`), OR best arm's paired geomean `call_ms` ratio lower 95% CI `> 0.99` vs `A0`. Record a scoped dead end for Comet Lake i9-10900K with shipped `OpenCells`.
- **PROMOTE FOR SECOND-BUILD (`jcc32`) CONFIRMATION (never CPU-model-specific production dispatch!):** best pinned arm achieves paired geomean `call_ms` ratio **upper 95% CI `< 0.95`** (`<= 120.7 ms`), `maxrss <= 1.05× A0` (remember `bound_assigned=true` caps `pre_cap` at `~33 MiB`!), and **no guard corpus** (`distinct`, `text`, `random`, `runs`) upper 95% CI `> 1.02`. Note: production gating must use generic portable thread/topology criteria (or explicit opt-in API), never CPU model strings.
- **SMALL GAIN / WAIT FOR `OpenCells` SHRINKAGE:** upper 95% CI `∈ [0.95, 0.98]`, or `E_pair_meas ∈ (1.10, 1.35)` — do **not** promote standalone; re-evaluate only after `OpenCells` L2/L3 footprint shrinks.
- **Sibling pairing verdict (`A3 vs A2`):** adopt `SiblingPaired` over `GlobalFifo` only if `A3 / A2` upper 95% CI `< 0.985`; otherwise keep simpler `GlobalFifo` (role-pinned) since our simulator predicts pure pairing is worth only `0.3–3.4 ms` depending on real `c_xfer`.
- **Tiny-block / window verdict (`A4 vs A3`):** adopt `W=74` (or Open-block-weighted window) over `W=40` only if `A4 / A3` upper 95% CI `< 0.97` with `maxrss` and L3 misses bounded.
