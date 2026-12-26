# Minimal Admissible i9-10900K Falsification Matrix (`smt-hol-priority-and-dedicated-finish`)

Status: **FROZEN DRAFT PROPOSAL — NOT QUEUED, NOT DISPATCHED, NO HEAVY CI.**

Anchored in fresh `v0.5.38` i9-10900K evidence (`origin/evidence 042915f95`, `bench-ten-worker-memory-traffic-i9`, 2026-12-26T19:12Z):
- `default base x4 10T`: **`127.09 ms`** wall (`jcc32`: `127.37 ms`), **`961.16 ms` user + `255.64 ms` sys = `1,216.80 core-ms`** (`busy = 9.57`), **`219,041` minor faults**, **`3.254 GB` IMC DRAM** (`1.414R + 1.840W`), **`5,996.6 M` cycles (`4.897 GHz`)**, `stall_mem = 24.4%`, `stall_l1d = 15.7%`, `rs_sb = 9.6%`.
- Distinct from the primary 10-worker `83.88 ms` objective. This investigates the **14–20 logical-thread** frontier only.

## 1. Why This Matrix Replaces Larger Sweeps

Event-driven replay (`replay.py`, anchored to `1,216.80 core-ms` and clean min-of-4 `wd-x4-blocks.csv`) already pruned three suboptimal regions before spending a single i9 minute:
- **Drop `10P+4F_smt` (14T):** Finish-starved (`137.7 ms` in A even at `α_smt = 1.00`, `134.2 ms` in B at `α_smt = 1.25`).
- **Drop `8P/9P_solo + F_FF` dedicated-Finish-core topologies:** Strictly dominated by `10P+8F/10F_smt` across A/B/C (even with `-50 ms` `OpenCells` 8→9 cliff relief!), and regresses `text`/`random` (`1.10×`).
- **Drop `solo_first_lpt` (compressed-size LPT lookahead):** Strictly worsens ordered-offset HoL queues (`+7.0` to `+16.7 ms` on `10P+8F`).
- **Shift primary arm from `10P+6F` (`PLAN_I9.md`) to `10P+8F` and `10P+10F`:** Once `v0.5.38`'s `255.6 ms` kernel fault share (`f_sys = 47–57%`) and `1/α_FP` Finish slowdown are charged, `10P+8F` beats `10P+6F` by **`15.8 ms` (A) / `5.7 ms` (B)** and widens the break-even `α_smt` ceiling from `1.48×` to **`1.76–1.85×` (`η_smt = +0.08..+0.14`)**.

## 2. Stage 1 — Falsification Screen (~3 min, `wikidata-x4` only, `default` build)

12 paired rotated rounds per arm, fresh process per child, exact FNV-64/SHA-256 parity vs `libbzip2` / `mibz2::decode_parallel`, `W = 40`, `elastic = true`:

| # | Arm | Threads | Topology (generic sysfs `thread_siblings_list`) | `hol_gap` | Purpose |
|---:|---|---:|---|---:|---|
| 1 | `base_10H` | 10 | Unmodified `v0.5.38` `decode_parallel` | — | Anchor (`~127.09 ms`) |
| 2 | `10P+8F_pinned` | 18 | 10 distinct physical cores (`P`) + 8 idle siblings (`F`) | 0 (FIFO) | **Primary candidate** (keeps 2 solo `P` cores) |
| 3 | `10P+10F_pinned` | 20 | 10 distinct physical cores (`P`) + 10 idle siblings (`F`) | 0 (FIFO) | Max Finish headroom / zero HoL asymmetry |
| 4 | `10P+8F_unpinned` | 18 | OS scheduler (no affinity) | 0 (FIFO) | Measures CFS core-pairing penalty vs #2 |
| 5 | `10P+8F_solo1_g2` | 18 | Same as #2 | 2 (`solo_first`) | Checks HoL-gap lever (predicted null `±0.8 ms`) |

*Note: All arms use the **fixed** `solo_first_hol.rs` protocol (multi-epoch growth, spawn-error cancellation, zero early-length CRC bypass, `#![forbid(unsafe_code)]`). No CPU-model-specific production dispatch.*

## 3. Required Measurements (Separating Extra Compute from Wall Speedup)

Every run MUST record:
- **Wall & resource totals:** `call_ms`, `user_us`, `sys_us`, `busy_cores = (user+sys)/call`, `minflt`, `maxrss_kb`, `fnv64`, `others_busy`.
- **Hardware counters (`perf` + IMC):** `cycles`, `cycles:u`, `cycles:k`, `instructions`, `stall_mem`, `stall_l1d`, `rs_sb`, `llc_miss`, `offcore_rfo`, IMC read/write GB.
- **Per-role counters (atomic accumulators outside hot loops):** `plan_role_ms`, `fin_role_ms`, `plan_overlap_ms`, `fin_overlap_ms`, `epochs`, `peak_bufs`, `peak_buf_mib`, `cross_core_xfer_pct`, `sched_getcpu()` histogram.

From these, extract the **measured** Comet Lake parameters:
- True `v0.5.38` `Plan : Finish` split (resolving Scenario A vs B vs C).
- Effective symmetric `α_smt` and asymmetric `(α_PF, α_FP)`, plus `η_smt = 1/α_PF + 1/α_FP - 1`.
- Measured kernel fault scaling `gamma_k` from `cycles:k` growth at `18T`/`20T` vs `10T` (`minflt` stays `~219k`).
- Extra contended compute `Δ_core_ms = core_ms - base_core_ms` (expected `+220..+285 core-ms` even on a `-27..-34 ms` wall win!).

## 4. Stage 2 — Gated Confirmation (~3–5 min, ONLY if Stage 1 clears `upper 95% CI < 0.96`)

1. Second code layout (`jcc32`) on `wikidata-x4` (12 paired rounds) comparing `base_10H` vs winning Stage 1 arm.
2. Guard corpora (8 paired rounds each, `default`): `wikidata-x1`, `wikidata-distinct`, `text`, `random`, `records`, `runs`, `pattern`.
3. Window-depth check (`W ∈ {24, 40, 60}` on winning arm, `wikidata-x4`): verifies the replay's sharp knee (`W=16` loses `+15..25 ms`; `W=60` may gain `-3.7..5.2 ms` at higher `buf.pre` RSS).

## 5. Frozen Falsification & Decision Criteria

| Outcome | Criterion (paired geomean `wall` ratio vs `base_10H`) | Action |
|---|---|---|
| **STOP (falsified)** | Best of arms 2–4 has **lower 95% CI > 0.99** (equivalently measured `α_smt > 1.76×` / `η_smt < +0.14` in A/B, or `> 1.65×` / `η_smt < +0.21` in C, or `gamma_k > 0.10` wiping out `Finish` offload) | Record scoped dead end for zero-`Decoder` SMT Finish offloading on Comet Lake with shipped `OpenCells`. |
| **SMALL GAIN / WAIT** | Upper 95% CI ∈ `[0.95, 0.99)` | Do not wire into default; re-evaluate only after `ten-worker-l3-residency` shrinks `OpenCells` or `fresh-output-pay-once` cuts `cycles:k` (`255.6 ms`). |
| **ADVANCE (candidate)** | Upper 95% CI **`< 0.95`** (`<= 120.7 ms`) in **both** `default` and `jcc32`, **all guards upper 95% CI `<= 1.02`**, `maxrss <= 1.05×` (check `buf.pre` cap growth!), exact parity + malformed tests pass | Open a separate bounded integration design gated purely on generic runtime topology (`physical_cores`, idle siblings, explicit caller thread budget) — never CPU-model strings. |

## 6. Non-Duplication Note

- Does **not** touch `bench/workstation-queue.txt`, `idle-smt-finish` (`program-emit-tile-size`, `direct-pool-lifecycle`), `smt-finish-backpressure` (byte-budgeted backpressure, piggybacked recycling), `smt-sibling-pairing-interference` (same-core `Plan_k -> Finish_k` L2 handover), or active 10W work (`#4104`, `#4105`, `#4106`, `#3923`).
- Before queueing, coordinate with the `idle-smt-finish` and `smt-sibling-pairing-interference` holders so only **one** merged i9 SMT screen runs (fold `10P+8F_pinned` + `10P+10F_pinned` + `cycles:k` fault scaling into that single run if shared!).
