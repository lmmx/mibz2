# Minimal Frozen i9-10900K Qualification Proposal (`direct-plan-finish-smt-protocol`)

Status: **PROPOSAL ONLY — NOT QUEUED, NOT DISPATCHED, NO `src/` OR `bench/workstation-queue.txt` CHANGE.**

## 1. Scope & Non-Overlap

- Distinct frontier: **14–20 logical threads (`10P + F_smt`)** on fresh `decode_parallel` (`&[u8] -> Vec<u8>`).
- Does **NOT** conflate with the primary 10-worker `83.88 ms` (`10 GB/s`) objective.
- Does **NOT** resurrect extra full `OpenCells` workers (`#3296`: 19 decoders = `192.89 ms`, `1.709×` RSS — dead).
- Does **NOT** duplicate active 10-worker stage-pool / separate-page-tape work (`#4104` / `#4109`, `#4105` / `#4106`, `#4110`, `#4111`).
- No CPU-model-specific production dispatch: any future production gate must use general topology properties (`logical_cpus >= P + F`, `physical_cores >= P`, `smt_siblings >= 2`) and pass `tests/cpu_identity.rs`.

## 2. Why `PLAN_I9.md` (`0d055ac5`) Needs This Smaller, Repaired Experiment

Our audit of `research/direct-plan-finish-split @ 0d055ac5` found:
1. **`candidate_smt.rs` protocol defects** (all fixed in `#![forbid(unsafe_code)]` [`candidate_smt_v2.rs`](candidate_smt_v2.rs)):
   - `st.need != 0` discarded all completed work and re-decoded via `budget::attempt_budget` instead of multi-epoch `carry.rebind(&mut dst[at..])`.
   - `spawn_scoped().ok()` could deadlock `run_finish` forever on spawn failure.
   - Separate `free.push` and `take` locks doubled mutex acquisitions (`4` locks/block vs `2` fused).
   - Elastic `Plan` exited early at `st.next == len` instead of helping drain tail `Finish`.
   - `mem::swap(&mut buf.pre, &mut s.ll)` leaked `900,000 B` `Decoder::scratch.ll` allocations into the shared `Buffer` pool on **789/792** tiny fallback blocks (`mean pre_len = 44.9 B`, `927/932` Open blocks also contaminated to `900,000 B`!).
2. **`index_peel` backpressure defect under `peel_all`**: bounding `st.next - st.peel_idx < W` instead of `st.in_flight_plan + st.live_bufs < W` lets `st.ready` grow unbounded (`177.5 MiB` peak at `F=2`, `110.4 MiB` at `F=4`, `38.4 MiB` at `F=6`!). Fixed in `candidate_smt_v2.rs` with `window_allows()`.
3. **`wd-x4-blocks.csv` 4.0 ms CFS quantum artifact**: 7 Open blocks had all 4 copies hit by a `4.0 ms` Linux scheduler quantum (`idx = 272, 277, 278, 377, 379, 388, 389`), inflating Open `plan` CV from **`0.251` → `0.564`** and `plan_x4` total by **`+112 ms`**.
4. **One-sided `PLAN_I9.md` SMT model**: omitted `β_finish`, applied `α_smt` to all 10 cores even when `F < 10`, and credited `1lk + tiny_inline` implicitly.

## 3. Minimal Admissible Physical Grid (5 Arms × 1 Corpus Primary + Guard)

Replace `PLAN_I9.md`'s 8-arm × 2-pinning grid with the **smallest decisive screen** (~12–18 min, 12 paired rotated rounds per cell, fresh process per child, `default` build first; confirm `jcc32` only on survivor):

| Arm | Threads | Affinity | `W` (`live_buf`) | `tiny_fix` | Purpose |
|---|---:|---|---:|---|---|
| `base_10` | 10 | `0..9` | 40 (shipped) | off | Shipped 10-worker control (`125.77 ms` anchor) |
| `base_10_tfix` | 10 | `0..9` | 24 | on | Apples-to-apples control isolating `tiny_fix` + `1lk` + `W=24` from SMT! |
| **`sib_10p6f_pin`** | 16 | `P:0..9`, `F:10..15` | 24 | on | Primary SMT candidate (4 solo cores, 6 paired cores) |
| **`sib_10p8f_pin`** | 18 | `P:0..9`, `F:10..17` | 24 | on | Peak-headroom SMT candidate (2 solo cores, 8 paired cores) |
| `sib_10p8f_unpin` | 18 | `all` (0..19) | 24 | on | Topology-agnostic check (does CFS pairing avoid starving a physical core?) |

**Corpus grid:**
- Primary: `wikidata-x4.bz2` (1,724 blocks, `838,800,784 B`, fresh output).
- Guards (run on `base_10_tfix` vs winning `sib_10p*` only): `wikidata-x1`, `text-x8`, `random`.

**Mandatory per-child telemetry (to measure `E_smt`, `α_plan`, `β_finish`, not guess):**
- Exact API wall ms, `in_api_core_ms`, `user_ms`, `sys_ms`, `minflt`, `VmHWM`, exact output SHA-256.
- Per-role CPU time and retired instructions/cycles: `plan_core_ms` (on `P` threads) and `finish_core_ms` (on `F` threads), plus `sched_getcpu()` histogram and `aperf/mperf` (effective frequency drop `f_turbo`!).
- `candidate_smt_v2::Stats`: `locks`, `plan_waits`, `finish_waits`, `window_stalls`, `same_core_handoffs`, `cross_core_handoffs`, `inline_tiny_finishes`, `peak_live_used_bytes`, `peak_live_pre_cap_bytes`.
- IMC read/write GiB (if available via `perf`) to measure actual `γ_l3_dram` directly!

**Direct empirical extraction of `(α_plan, β_finish, E_smt)` from one run:**
- `α_plan_eff = (plan_core_ms(sib) / plan_core_ms(base_10_tfix))` (adjusted for solo-core fraction `1 - F/10` or directly from paired cores).
- `β_finish_eff = (finish_core_ms(sib) / finish_core_ms(base_10_tfix))`.
- `E_smt_obs = 1/α_plan_eff + 1/β_finish_eff`.

## 4. Frozen Decision Rule & Falsifiers (vs `base_10_tfix`, zero `tiny_fix` confound!)

| Verdict | Condition (paired geom-mean API wall ratio vs `base_10_tfix` on `wikidata-x4`) | Action |
|---|---|---|
| **PROMOTE** | Best `sib_10p{6,8}f` upper 95% CI **< 0.95** (≥ 5% gain over `base_10_tfix`, requires `E_smt >= 1.13–1.17` on Scenarios A/B, `>= 1.21` on C), **VmHWM ≤ 1.03×**, **all guard corpora upper 95% CI ≤ 1.02**, confirmed on `jcc32` | Open separate production-gate claim using topology-only dispatch (`logical >= P+F`, `physical >= P`, `smt >= 2`) |
| **SMALL GAIN / WAIT FOR A2** | Upper 95% CI ∈ `[0.95, 0.985]` (1.5–5% gain) | Re-test composed with `#4104` (separate page tape) & L3-footprint reduction, which directly raise `E_smt` |
| **STOP (FALSIFIED)** | Lower 95% CI **> 0.99** in **both** pinned and unpinned modes (equivalently **`E_smt_obs < 1.05–1.07`** on Scenarios A/B, or `< 1.10` on C/G, or `+2%` turbo drop pushing effective `E_smt` below `1.07`) | Close `10P + F_smt` Finish offload as a scoped dead end for Comet Lake-class 256 KiB L2 / 20 MiB L3 with shipped `OpenCells` |
| **ABORT** | Any byte/SHA-256 mismatch, deadlock/timeout, or `VmHWM > 1.10× base_10` | Immediate stop & incident |

## 5. Exact Falsification Boundary Summary (Apples-to-Apples vs `base_10_tfix`)

From `replay_smt.py` (`W=24`, `live_buf`, `tiny_inline + 1lk`, `ρ = 1.0`, default priced taxes):

| Scenario (`P / F` ms) | `base_10_tfix` | Break-even `E_smt*` (`F=6 / 8 / 10`) | `PROMOTE` `-5%` bar (`F=6 / 8 / 10`) | Ideal `E_smt=2.0` floor (`F=8`) |
|---|---:|---:|---:|---:|
| `A_finish_heavy` (`675 / 505`) | `121.58 ms` | `1.073 / 1.049 / 1.042` | `1.166 / 1.126 / 1.114` | `76.3 ms` (`+45.3 ms`) |
| `B_central` (`775 / 405`) | `121.51 ms` | `1.069 / 1.050 / 1.048` | `1.166 / 1.139 / 1.133` | `84.2 ms` (`+37.3 ms`) |
| `C_plan_heavy` (`950 / 230`) | `121.86 ms` | `1.054 / 1.047 / 1.049` | `1.217 / 1.211 / 1.213` | `100.5 ms` (`+21.4 ms`) |
| `G_text_guard` (`1062 / 118`) | `121.71 ms` | `1.102 / 1.093 / 1.096` | `1.531 / 1.505 / 1.516` | `111.7 ms` (`+10.0 ms`) |

*Note:* If adding `F` active SMT siblings causes an all-core turbo drop of `δ_f` (e.g., `δ_f = 2%`), add `~δ_f` directly to both the break-even and promote `E_smt` bars.
