# Minimal Frozen i9-10900K Qualification Proposal (`smt-finish-backpressure`)

Status: **PROPOSAL ONLY — NOT QUEUED, NOT DISPATCHED.**
(Do not conflate with the primary 10-worker 83.88 ms objective or the actively held `decoder-composition--idle-smt-finish` investigation.)

## 1. Purpose: Falsify or Confirm `E_smt` With Minimal Machine Time

Our event-driven per-core-pair SMT replay (`replay_smt.py`, driven by `wd-x4-blocks.csv` @ `0d055ac5`) established that:
1. `PLAN_I9.md`'s flat `α_smt = 1.25×` only slowed `Plan` (implicitly assuming `E_smt = 1.80`). Under realistic symmetric or asymmetric SMT contention, **aggregate SMT efficiency `E_smt = 1/β_P + 1/β_F`** is the decisive unknown.
2. Unpinned Linux CFS risks `Plan + Plan` mis-pairing (`p_mis ≥ 0.3` pushes `10P+6F` past `127.6 ms`, slower than `125.77 ms`).
3. Protocol design matters directly at 14–20T: `byte_cap(6 MiB) + sibling_local + piggyback + waiter_guard + detach_tiny(4 KiB)` cuts cross-core traffic (`xfer + rfo`) by **76.8%** (`556.0 → 129.2 MiB`), `Buffer` allocations from **49 → 28** (`pre_cap` `42.1 → 24.0 MiB`), and wakeups by **87–98%** vs `candidate_smt.rs`'s original `GlobalFifo` / `w40` / 2-lock design.

This minimal **5-arm screen** (~10–12 min, 12 paired rotated rounds, `default` build first) pins:
- the **true v0.5.38+ `Plan:Finish` core-ms split**,
- the **true Comet Lake `E_smt_meas = 1/β_P + 1/β_F`**,
- whether **explicit sibling pinning** avoids CFS `Plan+Plan` collapse, and
- whether **`detach_tiny` + `sibling_local` + `byte_cap`** delivers its modeled RSS/traffic advantage on real hardware.

## 2. Minimal Arm Matrix (5 Arms, Fresh Process Per Child)

Base: `bfa29cfd1ed54bc47b1376b6f72c2fbd9b8522b0` (with `candidate_bp.rs` staged out-of-tree; **no production dispatch change**, **no CPU-model-specific production dispatch**).

| Arm | Placement | Config | Role |
|---|---|---|---|
| `base_shipped` | unpinned `all` (20 CPUs) | unmodified `attempt_budget(data, 10, MAX_OUTPUT)` | Shipped 10W reference (`~125.77 ms`) |
| `base_10p` | `0..9` (physical cores) | unmodified `attempt_budget(data, 10, MAX_OUTPUT)` | Clean uncontended `Plan` & `Finish` core-ms denominator |
| `bp_10p6f_sib` | `P: 0..9`, `F: 10..15` | `candidate_bp` (`6 MiB`, `slot=64`, `elastic`, `piggyback`, `waiter_guard`, `SiblingLocal`, `detach_tiny=4096`) | 16T sibling-pinned test arm |
| `bp_10p10f_sib` | `P: 0..9`, `F: 10..19` | same as above with `F=10` | 20T sibling-pinned primary (lowest cross-core `xfer+rfo`: `187 MiB` vs `326 MiB` at `6F`) |
| `bp_10p10f_unpin` | unpinned `all` | same as `bp_10p10f_sib` | CFS `Plan+Plan` mis-pairing falsification control |

Optional 1-arm ablation (add only if `bp_10p10f_sib` beats `base_shipped`):
- `bp_10p10f_w40_fifo_nodet` (`block_window=40`, `GlobalFifo`, `detach_tiny=0`, `piggyback=false`, `waiter_guard=false`) to confirm protocol delta on bare metal.

Corpora:
- Primary: `wikidata-x4.bz2` (1,724 blocks, `838,800,784 B`).
- Guards (exact parity + regression check): `text.bz2`, `random.bz2` (and `wikidata-x1.bz2` if `bp_10p10f_sib` passes screen).

## 3. Required Per-Child Observables & `E_smt` Extraction

For each child, record:
- Wall time (`api_ms`), `user_ms`, `sys_ms`, `in_api_core_ms`, `minflt`, `VmHWM`, exact output length and SHA-256.
- Per-thread role (`Plan` vs `Finish`), `thread_cpu_ms`, and `sched_getcpu()` histogram (verifying physical-core pairing on `*_sib` and quantifying CFS mis-pairing on `*_unpin`).
- `BpStats` counters: `epochs`, `lock_ops`, `wake_ops`, `skipped_wakes`, `buf_allocs`, `buf_reuses_same_core`, `buf_reuses_cross_core`, `peak_live_buffers`, `peak_pending_bytes`, `peak_pre_cap_bytes`, `detached_tiny_blocks`, `sibling_handoffs`, `cross_core_handoffs`.
- Per-role `perf_event_open` (1 representative pass, non-timed): `cycles`, `instructions`, effective GHz, `LLC-load-misses`, `BE%`, and IMC read/write bytes.

### Exact Empirical SMT Efficiency Formula

Separate **hypothetical extra compute** from **measured SMT efficiency**:
- Measured `Plan` ratio: `β_P = mean_plan_core_ms(bp_10p10f_sib) / mean_plan_core_ms(base_10p)` (corrected for effective GHz delta if turbo differs from `4.94 GHz`).
- Measured `Finish` ratio: `β_F = mean_finish_core_ms(bp_10p10f_sib) / mean_finish_core_ms(base_10p)`.
- Empirical aggregate SMT efficiency: **`E_smt_meas = (1 / β_P) + (1 / β_F)`**.
- **Do NOT** report `hypothetical_freed_finish_ms` as a speedup; actual speedup is strictly the paired geometric-mean `api_ms(bp) / api_ms(base_shipped)`.

## 4. Frozen Decision & Falsification Rules

Evaluate on `wikidata-x4` paired geometric-mean `api_ms` ratio vs `base_shipped` (12 rotated rounds, 95% t-CI):

| Measured `Plan:Finish` regime | Break-even `E_smt*` | 2% gate `E_smt*` | 5% gate `E_smt*` | Source |
|---|---:|---:|---:|---|
| `A_58_42` (700/509 core-ms) | `1.099` | `1.130` | `1.175` | `replay_smt.py` (`10P+10F`, `SiblingLocal`, mid) |
| `V0533_64_36` (770/439 core-ms) | `1.119` | `1.165` | `1.227` | `replay_smt.py` (`10P+10F`, `SiblingLocal`, mid) |
| `B_66_34` (800/409 core-ms) | `1.134` | `1.176` | `1.243` | `replay_smt.py` (`10P+10F`, `SiblingLocal`, mid) |
| `C_81_19` (980/229 core-ms) | `1.308` | `1.419` | `1.614` | `replay_smt.py` (`10P+10F`, `SiblingLocal`, mid) |

1. **STOP (falsified):** `bp_10p10f_sib / base_shipped` lower 95% CI `> 0.99` (or `E_smt_meas < 1.15` in `A/V0533/B`, or `< 1.32` in `C`). Record a scoped dead end for zero-`Decoder` SMT Finish offloading with shipped `OpenCells` on Comet Lake.
2. **SMALL GAIN / FOLLOW-UP:** upper 95% CI ∈ `[0.95, 0.98]`. Keep `candidate_bp.rs` dormant until smaller `OpenCells` scratch (which reduces `β_P` / `β_F` directly) is available for re-screening.
3. **ADVANCE (screen pass -> `jcc32` + full guard corpora):** upper 95% CI `< 0.95` (`< 119.48 ms`), `VmHWM ≤ 1.03 × base_shipped`, zero guard upper 95% CI `> 1.02`, and 100% SHA-256 parity. Only *after* generic topology-based eligibility (never CPU-model-specific dispatch!) and independent review could a PR be considered.
4. **CFS caveat:** if `bp_10p10f_sib` passes while `bp_10p10f_unpin` regresses (`> 1.00×`), document that explicit sibling affinity is a mandatory prerequisite — never ship unpinned role-split.
