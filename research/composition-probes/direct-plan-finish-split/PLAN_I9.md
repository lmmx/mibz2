# Frozen i9-10900K Qualification Plan (`direct-plan-finish-split`)

Status: **DRAFT FOR INDEPENDENT REVIEW — NOT QUEUED, NOT DISPATCHED.**

## 1. Candidate & Control

- Base: `29ce1ebc829a26a770188988df7dc0b1af9ec30c` (post-0.5.38 master; `decode_parallel` on Wikidata x4 at `T=10` unrestricted = **125.77 ms**, `T=20` unrestricted = **126.02 ms**, `1,209.2` in-API core-ms, `9.61` busy cores, `904 MiB` RSS).
- Candidate: [`candidate_smt.rs`](candidate_smt.rs) — `#![forbid(unsafe_code)]`, dual-`Condvar` (`plan_cv`, `finish_cv`), `P=10` physical-core `Decoder`s (`OpenCells` count **unchanged at 10**) + `F ∈ {4, 6, 8, 10}` zero-`Decoder` Finish-only threads on otherwise-idle SMT siblings, `window = 40`, `elastic` fallback (`Plan` helps `Finish` if window fills; `Finish` never allocates a `Decoder`).
- Control: unmodified `budget::attempt_budget(data, 10, MAX_OUTPUT)` (`base`).
- Diagnostic negative controls (verify model): `split_strict(7P, 3F)`, `split_strict(6P, 4F)`, `split_elastic(7P, 3F)`, `fused_scan`.
- Stopped (do NOT include in i9 qualification): `wave(K)` (barrier tax `+25–72 ms` at L3-resident `K`), `two_phase` (`+34.1%` steady-state Callgrind LL misses, `+77,868` faults, `+304 MiB` cold `Program`+tape, `+14.5%` VM CPU).

## 2. Frozen Predictions (i9-10900K, Wikidata x4, fresh output, `838,800,784 B`)

Because this 4-vCPU VM has no SMT, the effective SMT sibling contention multiplier `α_smt` on `Plan` (`OpenCells` + `front-ranks` + `wiring` + `chase`) is unknown until measured on bare metal. Forecasts across the three `Plan:Finish` scenarios (`A`: 700P/509F, `B`: 800P/409F, `C`: 980P/229F; 1,209 core-ms total):

| Arm | Pre-SMT discrete-event floor (A / B / C) | Break-even `α_smt` vs 125.77 ms | Forecast at `α_smt = 1.25` (A / B / C) | RSS Δ vs `base` |
|---|---:|---:|---:|---:|
| `base` (10W homo) | 123.2 / 123.7 / 126.4 ms | — | 125.8 ms (measured) | 0 |
| `split_smt(10P, 4F)` | 128.1 / 103.2 / 99.5 ms | 0.98× / 1.22× / 1.26× | 160 / 129 / 124 ms | +1–3 MiB |
| **`split_smt(10P, 6F)`** | **85.7 / 81.6 / 98.9 ms** | **1.47× / 1.54× / 1.27×** | **107 / 102 / 124 ms** | **+1–4 MiB** |
| **`split_smt(10P, 8F)`** | **71–80 ms (Plan-bound)** | **1.57×–1.80×** | **88 / 100 / 123 ms** | **+2–5 MiB** |
| `split_smt(10P, 10F)` | 71–80 ms (Plan-bound) | 1.57×–1.80× | 88 / 100 / 123 ms | +2–6 MiB |
| `split_strict(6P, 4F)` (neg. ctrl) | 128.1 / 134.3 / 164.3 ms | — | >= 126 ms (unless L3 relief > 10 ms) | -6 to -10 MiB |
| `split_strict(7P, 3F)` (neg. ctrl) | 170.4 / 137.1 / 140.9 ms | — | >= 130 ms | -4 to -8 MiB |
| `fused_scan` (ablation) | ~125.3 ms | — | -0.2 to -0.5 ms | 0 |

**Note on explicit CPU pinning for the i9 test:** Compare both (1) **unpinned** `all` (20 logical CPUs) and (2) **explicit sibling pairing** (`Plan` on physical cores `0..9`, `Finish` on SMT siblings `10..19` via `pthread_setaffinity_np`) — because Linux CFS may otherwise schedule two `Plan` workers on siblings of one physical core and starve another core! Also record `sched_getcpu()` distribution, per-role CPU time (`Plan` vs `Finish`), `in_api_core_ms`, `user_ms`, `sys_ms`, `minflt`, `VmHWM`, and IMC reads/writes.

## 3. Guard Corpora (Must Not Regress)

- `wikidata-x1` (431 blocks, 209.7 MB)
- `wikidata-distinct` (1,200 distinct blocks)
- `text`, `text-x8`
- `records`, `random`, `runs`, `pattern` (all verify exact parity + no regression > 1.02× under `elastic` mode when `Plan` dominates!)

## 4. Frozen Decision Rule & Falsifiers

One bounded attempt, 16 paired rotated rounds per cell, fresh process per child, exact SHA-256 parity against `libbzip2` / `mibz2::decode_parallel`, both `default` and `jcc32` builds:

- **PROMOTE (dispatch at `T >= 11` / SMT cores >= 10, unrestricted):** best `split_smt(10P, F)` (preferred `elastic`) achieves paired geometric-mean API ratio **upper 95% CI < 0.95** (≥ 5% / ≥ 6.3 ms gain, beating 119.5 ms) in **both** `default` and `jcc32`, with **peak RSS ≤ 1.03× `base`**, and **no guard corpus upper 95% CI > 1.02** (or lower-bounded gain on `wikidata-x4` with `text`/`random` neutral).
- **SMALL GAIN / FOLLOW-UP:** upper 95% CI ∈ `[0.95, 0.98]` (2–5% gain) — investigate pairing `Plan` + `Finish` with `ten-worker-l3-residency`'s smaller `OpenCells` (which lowers `α_smt` further by freeing L2/L3 for the SMT sibling!).
- **STOP (falsified):** if `α_smt` pushes `split_smt(10P, F)` >= `base` (lower 95% CI > 0.99) in both unpinned and sibling-pinned modes, record a scoped dead end for zero-`Decoder` SMT Finish offloading on `i9-10900K` Comet Lake with shipped `OpenCells`.
- **Expected composition with `ten-worker-l3-residency`:** Because `OpenCells` currently occupies >1 MiB/worker, SMT siblings compete heavily for the 256 KiB L2 and 20 MiB L3. If `ten-worker-l3-residency` shrinks active scratch per `Plan` worker, `α_smt` drops directly — making `candidate_smt.rs` **strictly multiplicative** with scratch shrinkage (and also multiplicative with A2/#4104 and #4105/#4106!).

## 5. Exact Next Steps

1. Independent peer review of `candidate_smt.rs` and `RECONCILIATION.md` (especially checking dual-`Condvar` wakeup liveness, `elastic` edge cases, and `#![forbid(unsafe_code)]`).
2. Wait for `ten-worker-memory-traffic` (#4104) and `strip-constructor-lb64-i9` (#4105/#4106) i9 runs if reusing their exact queue harness; otherwise stage one self-contained `bench-smt-finish-split-i9` recipe (~20–30 min, 16 rounds).
3. Record whether `Plan` actually runs at `700–800 core-ms` on v0.5.38 i9 (vs `stage-counters-i9`'s v0.5.33 `888P/509F`), which immediately pins Scenario A vs B vs C.
