# `decoder-composition--smt-hol-priority-and-dedicated-finish`

Distinct **14–20 logical-thread** performance frontier of fresh `decode_parallel` on `i9-10900K` (10 physical cores / 20 SMT threads), using 10 full `Open` planning workers and lightweight Finish-only helpers on otherwise-idle SMT siblings.

- **Scope boundary:** Distinct from the primary 10-worker `83.88 ms` objective, from held `decoder-composition--idle-smt-finish` (`idle-smt-finish-offload`, `direct-pool-lifecycle`, `program-emit-tile-size`), from held `decoder-composition--smt-finish-backpressure` (byte-budgeted backpressure, piggybacked buffer recycling, waiter-guarded wakeup), from held `decoder-composition--smt-sibling-pairing-interference` (same-core `Plan_k -> Finish_k` L2 handover, unpinned vs role-pinned global queue), and from active 10W work (`#4104`, `#4105`, `#4106`, `#3923`).
- **No heavy CI, no i9 dispatch, no queue change, no PR, no merge, no CPU-model-specific production dispatch, no early-length CRC bypass.**

## 1. Fresh `v0.5.38` i9-10900K Anchor (`origin/evidence 042915f95`)

From `bench-ten-worker-memory-traffic-i9` (landed 2026-12-26T20:01Z, bare-metal i9-10900K):
- **`default base x4 10T`:** **`127.09 ms`** wall (`jcc32`: `127.37 ms`), **`961.16 ms` user + `255.64 ms` sys = `1,216.80 core-ms`** (`busy = 9.57`), **`219,041` minor faults**, **`3.254 GB` IMC DRAM** (`1.414R + 1.840W`), **`5,996.6 M` cycles (`4.897 GHz`)**, `stall_mem = 24.4%`, `stall_l1d = 15.7%`, `rs_sb = 9.6%`.
- **Key realization (`sys_ms` = Finish fault share!):** Across `x4` (`1.167 µs/fault`), `distinct` (`1.118 µs/fault`, `768.6 ms` sys on `687,614` faults), and `runs` (`0.974 µs/fault`), **`~239 ms` of `x4`'s `255.6 ms` `sys_ms` is `Finish`'s first-touch output page faults + zeroing** (`204,785` output pages). That makes **47–57% of `Finish`** kernel-mode page-fault work (`cycles:k`), not pure user ALU!
- **`base 8T` reference:** `164.14 ms` (`1,330.2u + 378.8s`, `busy = 10.41`, **`4.547 GB` DRAM**).

## 2. Telemetry Audit of `wd-x4-blocks.csv` (`direct-plan-finish-split`)

- **Raw vs clean (min-of-4-copies):** Raw CSV totals (`3,851 ms Plan / 1,030 ms Finish`) were 2.5× inflated by 4-vCPU VM CFS spikes (`193/233` Open blocks spiked). After min-of-4 stripping, **8/233 Open blocks remain genuinely `>3 ms` in all 4 copies** (`b=270, 272, 277, 278, 377, 379, 388, 389`; clean `max/mean = 4.17×`, `CV = 0.564`).
- **Free compressed-size predictor:** `in_bytes = (bits[i+1]-bits[i])/8` correlates **`r = 0.662`** with clean `plan_ns` and **`r = 0.885`** with `finish_fresh_ns`. The 8 slow Open blocks have `in_bytes = 66.8–109.0 KiB` (vs typical `~45 KiB`).
- **`buf.pre` RSS risk:** `pre_len + prog_heap` averages `342.7 KiB/Open` (`max = 567.9 KiB`), but `pre_cap` hits `900,000 B` on **`1,716 / 1,724` (99.5%)** of blocks — so `W=40, F=10` (up to 50 live buffers) can hit **`50.9 MiB` RSS** even though active `prog_heap+tape` stays `~10.6–11.5 MiB`.

## 3. Ranked Findings (`replay.py` — Event-Driven Dynamic Core-Pair Replay)

All runs anchored at `1,216.80 core-ms`, charging dynamic sibling overlap (`α_PF`, `α_FP`, `α_FF`), kernel fault contention (`gamma_k = 0.015`), cross-core `Program+tape` transfer (`5 ns/KiB`), L3 buffer tax (`0.5%` per 10 buffers above 20), `Mutex`/futex (`2.0 µs` split vs `0.8 µs` homo), extra thread spawn/join (`0.08 ms/thread` beyond 10), and fixed serial tail (`4.85 ms`). See [`results/replay-summary.txt`](results/replay-summary.txt).

| Rank | Finding / Mechanism | Scenario A (`58:42`) | Scenario B (`65:35`) | Scenario C (`80:20`) | Verdict |
|---:|---|---:|---:|---:|---|
| **1** | **`10P+8F_smt` (18T) / `10P+10F_smt` (20T), `W=40..60`, FIFO** (`α=1.25`) | **`100.0` / `96.4 ms`** (`+253/+283` extra core-ms) | **`103.5` / `103.1 ms`** (`+229/+238` extra core-ms) | **`117.3` / `117.6 ms`** (`+137/+142` extra core-ms) | **ADVANCE to minimal i9 screen.** Beats `10P+6F` (`PLAN_I9.md`'s pick) by **`15.8 ms` (A) / `5.7 ms` (B)** and widens break-even `α_smt` to **`1.65–1.83×` (`η_smt >= +0.09..+0.21`)**. |
| **2** | **Reorder window knee `W`** (`10P+8F/10F`, `α=1.25`) | `W=16: 113.9–115.7 ms` vs `W=40: 96.4–100.0 ms` | `W=16: 123.3–123.4 ms` vs `W=40: 103.1–103.5 ms` | `W=16: 141.8–142.6 ms` vs `W=40: 117.6 ms` | **LOAD-BEARING CONSTRAINT.** `W=16` loses **`+15 to +25 ms`** to the 8 heavy Open blocks; `W=32..60` is the knee (`W=80` starts L3 regression). |
| **3** | **Kernel fault scaling (`gamma_k`) vs transfer (`xfer`)** (`B, 10P+6F`) | — | `gamma_k 0→0.08`: **`+12.7 ms`** vs `xfer 0→30 ns/KiB`: **`+1.3 ms`** | — | **Top unmeasured physical risk:** `cycles:k` contention on `255.6 ms` `sys_ms` matters **~10× more** than cross-core `Program+tape` transfer. Must be measured on bare-metal i9. |
| **4** | **`solo_first` HoL-gap (`gap=2..4`)** (`α_PF=1.60, α_FP=1.20`) | neutral | `W=40`: `-0.54 / +0.46 / -0.83 ms` | neutral | **NEUTRAL/MARGINAL (±0.7%).** Keep `hol_gap=0` (FIFO) default; expose opt-in for one control arm in Stage 1. |
| **5** | **`10P+6F_smt` (16T)** (`α=1.25`) | `115.8 ms` | `109.0 ms` | `116.9 ms` | **Subordinate to `10P+8F/10F`:** `PLAN_I9.md` underestimated by `+20–34 ms`; break-even `α_smt = 1.48–1.61×` (`η_smt >= +0.24..+0.35`). |
| **6** | **`10P+4F_smt` (14T)** (`α=1.25`) | **`147.2 ms`** (`137.7` at `α=1.00`!) | **`134.2 ms`** | `119.0 ms` | **STOP for A/B.** Finish-starved unless `Plan >= 80%`. |
| **7** | **`8P/9P_solo + F_FF` dedicated Finish cores** (even `-50 ms` 8→9 cliff relief) | `183.2 ms` (`8P+4F_2FF`) | `153.0 ms` (`8P+4F_2FF`) | `126.3 ms` (`8P+4F_2FF`) | **STOP.** Strictly dominated by `10P+8F/10F_smt`; regresses `text`/`random` 90:10 guard to **`1.102×`** (vs `0.956–0.960×` for `10P+F_smt` elastic). |
| **8** | **`solo_first_lpt` (compressed-size LPT lookahead)** | **`+7.0 ms`** on `10P+8F` | **`+13.7 ms`** on `10P+8F` | **`+16.7 ms`** on `10P+8F` | **STOP.** Skipping `scan_lo` for heavy blocks starves ordered-offset `Finish`. |

**Extra compute vs wall speedup:** Even on a winning `-27.4 to -34.1 ms` wall run, `10P+8F/10F_smt` **adds `+229 to +283 core-ms` (+19–23% total CPU)** from `71–85%` physical-core overlap. Always measure `wall_ms`, `user_us`, `sys_us`, `cycles:u`, `cycles:k`, and `busy_cores` separately.

**Asymmetric interference (`α_PF` vs `α_FP`):** On `B, 10P+6F`, `α_FP` (Plan slowing Finish) costs **1.5× more** than `α_PF` (`+19.1 ms` vs `+12.6 ms` across `1.10 → 1.80`).

## 4. Safe Survivor Prototype (`solo_first_hol.rs`) & Bugs Caught

[`solo_first_hol.rs`](solo_first_hol.rs) (`#![forbid(unsafe_code)]`, zero warnings, zero errors) fixes **four concrete defects** discovered in `direct-plan-finish-split/candidate_smt.rs`:
1. **Terminal `Condvar` lost-wakeup hang (CRITICAL — caught live during fuzz/edge testing!):** Both `candidate_smt.rs` and our first draft skipped `notify_all()` when `st.front` reached `st.pending.len()`, stranding parked `Finish` siblings forever (observed live on `trailing_garbage: strict`). Fixed by waking all waiting `Finish` and `Plan` threads whenever `st.failed || st.need != 0 || st.front >= st.pending.len()` (or `st.assigned >= st.tags.len()`).
2. **Thread-spawn failure deadlock:** `candidate_smt.rs` used `spawn_scoped().ok()`, risking infinite `finish_cv.wait()` if `Plan` spawns fail. Fixed by cancelling immediately on any spawn error.
3. **Work-discarding growth restart:** `candidate_smt.rs` discarded all completed blocks and restarted `budget::attempt_budget` on `st.need != 0`. Fixed with `contiguous.rs`-style incremental multi-epoch `carry.rebind(&mut dst[at..])`.
4. **Serial wake cascade:** Wakes up to `ready_prefix` waiters via `notify_all()` when a slow HoL block unblocks multiple consecutive ready blocks.

### Verification ([`results/verify-output.txt`](results/verify-output.txt), offline on clean `bfa29cfd1` archive)
- **Exact byte & FNV-64 parity:** 6 direct corpora (`text_6m_9`, `text_3m_1`, `records_6m_9`, `random_2m_9`, `multistream`, `wiki_mix_6m_9`) × 8 configs (`fifo`, `solo1 g=2/4`, `lpt`, `tight_win4`, `all_shared_4p4f`, `strict`, `single_1p1f`) = **48/48 exact**, plus 3 `>24×` zip-bomb cap corpora (`runs_4m_9`, `pattern_4m_1`, `wiki_like_6m_9`) = **3/3 clean `None` fallback matching `contiguous.rs`**.
- **Multi-epoch incremental growth:** **8/8 exact across `3..7` epochs** (`step = 1 MiB` elastic, `step = 2 MiB` strict).
- **Output limit enforcement:** `limit - 1` refused cleanly; exact `limit` succeeded (`7 epochs`).
- **Malformed/truncated/CRC-flip differential parity:** **`edges=9×3 + fuzz=150: ref_err=150 ref_ok=0 false_ok=0`** (zero silent CRC bypasses!).

## 5. Ranked Handoff & Reproduce

1. **Fold [`MINIMAL_I9_MATRIX.md`](MINIMAL_I9_MATRIX.md) (~3 min Stage 1 falsification screen)** into the single coordinated bare-metal i9 SMT run: `base_10H`, **`10P+8F_pinned`**, **`10P+10F_pinned`**, `10P+8F_unpinned`, `10P+8F_solo1_g2` at `W=40` with `cycles:k`, `cycles:u`, IMC R/W, and per-role overlap counters.
2. **Apply the terminal `Condvar` lost-wakeup fix + spawn-error cancel + multi-epoch continuation** to whichever SMT candidate advances (`candidate_smt.rs` should NOT run on i9 unpatched!).
3. **Do NOT waste i9 time** on `10P+4F`, `8P/9P_solo + F_FF`, or `solo_first_lpt`.

```sh
python3 research/composition-probes/smt-hol-priority-and-dedicated-finish/replay.py
python3 research/composition-probes/smt-hol-priority-and-dedicated-finish/stage_verify.py /tmp/staged-solo-first-hol
RUSTUP_AUTO_INSTALL=0 cargo run --manifest-path /tmp/staged-solo-first-hol/Cargo.toml --locked --release --example verify_solo_first_hol -- /tmp/verify-hol-data
```
*(Caveat: VM has 4 non-SMT cores; no i9 wall timings claimed until `MINIMAL_I9_MATRIX.md` runs.)*
