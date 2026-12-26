# `smt-finish-backpressure`: Protocol Audit, Backpressure, Asymmetric SMT Replay & `candidate_smt_v2`

Focused, non-overlapping follow-up to `research/direct-plan-finish-split` (`0d055ac5798d815749a3bc34a2e9dde37f2a84e8`) on the distinct **14–20 logical-thread frontier** (`10` full `OpenCells` `Plan` workers + `F ∈ {4..10}` zero-`Decoder` `Finish` helpers on otherwise-idle SMT siblings). Does **not** conflate with the primary 10-worker `83.88 ms` (`10 GB/s`) target, does **not** resurrect full extra `OpenCells` workers (`#3296` lost at `192.89 ms`, `1.709×` RSS), and touches **zero** `src/` production files, queues, or i9 runs.

## Ranked Findings & Verdict

1. **Critical Bug Found & Reproduced in `0d055ac5`'s `candidate_smt.rs` (`v1_repro_exit=124`):**
   - `candidate_smt.rs` (`smt_v1`) only calls `finish_cv.notify_one()` when `st.pending.get(st.front).is_some_and(Option::is_some)`. When a worker pops the **final block** (`st.front == st.pending.len()`), `pending.get(st.front)` is `None`, so **no `notify_all()` is sent**. Other `Finish` threads (including the calling thread!) deadlock permanently in `finish_cv.wait(st)`.
   - `0d055ac5`'s `driver.rs` never actually executed `candidate_smt.rs` (`split_smt` routed to `probe.rs`'s `SplitMode::Strict` with `notify_all()` thundering herds).
   - **Five additional defects fixed in [`candidate_smt_v2.rs`](candidate_smt_v2.rs) (`#![forbid(unsafe_code)]`, 0 warnings):**
     1. **Lost final-block exit wakeup** → `wake_all(st)` when `st.front == st.pending.len()` (`500/500` stress runs clean).
     2. **Spawn-failure deadlock** (`.spawn_scoped(...).ok()` silently dropped errors) → cancel pool immediately on spawn error.
     3. **Missing multi-epoch output growth** (`st.need != 0` discarded all work and replayed `attempt_budget`) → full `attempt_smt_with` epoch-carry loop (`80/80` matrix exact, zero re-decoded blocks, no early-length CRC bypass).
     4. **Unbounded scratch residency** (`window = 40` slots with no byte cap and unbounded `free` pool: `13.39 MiB` mean Open, `19.66 MiB` p95, `22.18 MiB` max Open, `61.09 MiB` worst-case with `900 KiB` `pre_cap` retention) → `window_bytes` backpressure (deadlock-free head-of-line rule) + `max_free` cap + optional `shrink_pre_over`.
     5. **Waiter-blind `Condvar` wakes & `probe.rs` `notify_all` herd** → `plan_waiters`/`finish_waiters` counters inside `Mutex` (`sys_ms = 10–40 ms` on VM).
     6. **No owner-locality / `budget_pub` `f_n` alignment** → portable `OwnerLocalSteal` policy (`steal_threshold=2`) + `f_n` clamped to `shape.workers`.

2. **Data Audit Correction on `wd-x4-blocks.csv` (`data_audit.py` → [`results/block-audit.json`](results/block-audit.json)):**
   - Combining `wd-x1-blocks.csv` + `wd-x4-blocks.csv` (min-of-5 per unique Wikidata block) proves **7 of 233 Open blocks retained a residual `+4,000 µs` host VM CFS preemption quantum across all 4 copies in `x4`**. Four (`blk 388, 389, 272, 377`) drop immediately from `6.05–6.53 ms` to `1.98–2.64 ms` on the 5th observation.
   - `Open plan_us` sum: `min4 = 378.93 ms (CV 0.564)` → `min5 = 360.42 ms (CV 0.438)` → `deq_4ms = 348.42 ms (CV 0.251)`. Max/median drops from `~5.0×` to `2.29×`.
   - Clean Open Pearson correlations: `plan vs in_bytes = 0.939`, `plan vs finish_warm = 0.894`, `plan vs finish_fresh = 0.886`, `plan vs tape_bytes = 0.826`, `lag-1 autocorr(plan) = 0.669`.

3. **Event-Driven Priced Replay (`sim_smt_protocol.py` → [`results/sim-smt-results.json`](results/sim-smt-results.json)):**
   - Calibrated `homo_10` reproduces i9 v0.5.38 (`125.77 ms` measured): `127.10–127.35 ms` across Scenarios A (`700P/509F`), B (`800P/409F`), C (`920P/289F`) with `T_serial = 4.85 ms`, `c_xfer = 15 µs`, `c_lock = 0.25 µs`, `c_wake = 3.5 µs`.
   - **Tiny-block slot-starvation trap:** Because Wikidata alternates `[tiny (0 B), Open (343 KiB)]`, a slot cap of `W=16` behaves like an **8-Open-block cap**, exploding HoL stalls to `+109–138 core-ms` and losing **`+18.5 ms`** (`115.67 ms` vs `97.15 ms`). Byte-bounded backpressure (`W=40, B=4 MiB`) eliminates HoL stalls (`0.0 core-ms`) while keeping peak pending residency at **`3.42–4.29 MiB`**.
   - **Steal threshold (`thr=2` vs `thr=1`) in `sibling_local 10P+10F`:** Letting 1 queued block wait for its L2-warm sibling cuts cross-core transfer from **`70.7%` (`9.11 core-ms`)** at `thr=1` down to **`7.8%` (`0.01 core-ms` — virtually only 0-byte tiny blocks stolen!)** at `thr=2`, at identical wall time (`95.49 ms` vs `95.44 ms`).
   - **`elastic` is mandatory at low `F`:** At Scenario B (`α_P=1.20, α_F=1.35`), `global_strict 10P+4F` regresses to **`140.58 ms`** (`+14.8 ms` slower than `base`!), whereas `global_elastic 10P+4F` runs **`105.43 ms`** (`-35.2 ms` faster than `strict`).
   - **Asymmetric SMT `(α_P, α_F)` & Falsifier `η_smt = (1/α_P + 1/α_F) - 1`:** `PLAN_I9.md` omitted `α_F` (slowdown on `Finish` from `Plan` + minor page-fault traps). Under symmetric `α_P = α_F = α` (`W=40, B=4 MiB`, priced `c_xfer=15 µs`, `l3_lambda=0.04`):
     - `promote (-5%, <= 119.48 ms)`: requires **`η_smt >= +0.11`** (`α <= 1.80`) on Scenarios A & B, **`>= +0.15`** (`α <= 1.72`) on Scenario C.
     - `falsified (>= 125.77 ms)`: occurs at **`η_smt <= +0.02`** (`α >= 1.96`), or when `Finish` minor-page-fault traps push `α_P >= 1.60` with `α_F >= 2.20` (`120.0 ms` on Scenario B).
     - `sibling_local 10P+10F (thr=2)` beats `global_elastic 10P+6F` by **`-2.91 ms`** at `baseline_priced` (`98.50` vs `101.41 ms`), `-3.62 ms` at `high_xfer_25us`, and `-5.63 ms` on heavy-tail `min4` (`103.90` vs `109.53 ms`).
   - **Hypothetical vs actual speedup:** At Scenario B (`α_P=1.25, α_F=1.50`, `η_smt=+0.467`), fungible compute (`14.7` cores) predicts `87.3 ms`, whereas actual role-bound replay predicts **`98.5–101.4 ms`** (**`~11–14%` gap** because `Finish` helpers cannot execute `Plan`). SMT Finish-split alone cannot reach `83.88 ms` (`10 GB/s`) without `Plan` cost reductions (`#4104`/`#4105`/`#4106`/`ten-worker-l3-residency`).

4. **Verification & VM Telemetry (`driver_v2.rs` → [`results/vm-v2-telemetry.txt`](results/vm-v2-telemetry.txt)):**
   - **Exact parity (all `smt_v2` arms, `#![forbid(unsafe_code)]`, 0 warnings):** 6/6 synthetic corpora (including `rle_gt_900k_9` & `multistream_1_7_5`), **51/51** malformed/error parity cases vs `mibz2::decode_parallel`, **80/80** multi-epoch growth matrix (`step ∈ {1, 100K, 202K, 555554, 555555}`), reservation refusal after real writes (`grow_toward retries=21`), late corruption after multiple growths (exact `StreamCrc` error parity), **500/500** final-block exit-wakeup stress runs.
   - **Two telemetry lessons on the 64-block alternating corpus (`28.8 MiB`, VM-only 4-vCPU non-SMT — NOT i9 wall data):**
     - `OwnerLocalSteal` lifts owner-local `Plan → Finish` handoff from **`22.9%` (global FIFO)** → **`40.6%` (`thr=1`)** → **`62.5%` (`thr=2`, `B=4M`)** → **`78.1%` (`thr=2`, `B=2M`)** while keeping `sys_ms = 10–40 ms`.
     - **Do NOT set `shrink_pre_over = 640 KiB`:** on `synth_records`, `Vec` capacity exceeded `640 KiB` on Open blocks, triggering `pre_shrinks = 64` (100% churn, adding allocator overhead). Raise to `>= 1 MiB` (`1 << 20`) or rely on `max_free = p_n + f_n`.
     - **In-flight overshoot:** `window_bytes = 4 MiB` allows up to `~(P-1) × block_buf` overshoot when admitted workers complete together (`5.25 MiB` peak at `P=4`, `~7 MiB` expected at `P=10` — still well under `candidate_smt.rs`'s `13.4–22.2 MiB`).

## Qualification Proposal

See [QUALIFICATION_PROPOSAL.md](QUALIFICATION_PROPOSAL.md): 5-cell minimal i9-10900K screen (`ctrl`, `v2_ge_6F_unpin`, `v2_ol_10F_unpin`, diagnostic `pin` pair), **no CPU-model-specific production dispatch**, **not queued / not dispatched**.

## Reproduce

```sh
python3 research/composition-probes/smt-finish-backpressure/data_audit.py
python3 research/composition-probes/smt-finish-backpressure/sim_smt_protocol.py
python3 research/composition-probes/smt-finish-backpressure/stage_v2.py /tmp/staged-v2
cargo build --manifest-path /tmp/staged-v2/Cargo.toml --locked --release --example smt_v2_driver
/tmp/staged-v2/target/release/examples/smt_v2_driver all
timeout 6 /tmp/staged-v2/target/release/examples/smt_v2_driver v1-repro  # exits 124 (deadlock)
```
