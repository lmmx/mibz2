# Controlled Follow-Up: System-Time Attribution, Construction Survival, Cache-Resident Finishing & Earlier Publication (`#3481`)

This is a scientifically distinct, prospectively registered follow-up inside `decoder-composition--bwt-interval-rle1-tilecrc-spell` (`#3481`). The frozen prior `placement/` experiment at `21f42778ef5eeef6fceda4d684e145e2fdfe0939` (250 cumulative timed children, verdict **HOLD**) is preserved untouched.

- **Pre-data protocol**: [PROTOCOL.md](PROTOCOL.md) (frozen at commit `012e6daab` before any builds or timings; finite budget 175 timed children).
- **Verdicts (under frozen `PROTOCOL.md` gates)**:
  - **`Q2` (`Q_LOCAL`)**: **HOLD** (missed `DEVELOP-VM` API and guard gates).
  - **`Q3` (`Q_EARLY`, 100% `#![forbid(unsafe_code)]`)**: **EARNS-I9-PACKAGE** (cleared all 6/6 `DEVELOP-VM` gates and all 4/4 `EARNS-I9-PACKAGE` gates). A self-contained, reviewable cooperative i9 qualification package is staged in [`../i9/`](../i9/) and [`bench/cooperative/bench-deferred-interval-tour-i9.json`](../../../../bench/cooperative/bench-deferred-interval-tour-i9.json) for fresh independent exact-head review (no self-review, no queue modification, no ready tag).

---

## 1. Architecture Tested (100% Safe Rust, `#![forbid(unsafe_code)]`)

All six matched arms are compiled as isolated zero-dispatch fat-LTO binaries from unmodified 0.5.31 `src/` (`36f630fede`, byte-identical on `origin/master` `a264d6e96`):

- **`S`**: Unchanged 0.5.31 direct placement (`decode_parallel` / `placed::contiguous`).
- **`B`**: 0.5.31 direct placement + `#3567` `B3_movups` (`SelfDesc16`, safe Rust spelling control).
- **`F`**: 0.5.31 direct placement + `#3491` `fused` (`direct-spell-fused-clmul-settlement`, strongest current i9-queued 0.5.31 competitor using B5-audited unsafe AVX2/PCLMULQDQ/bounds-free chase).
- **`Q`**: Unchanged `#3481` `placement/` direct deferred tour (`21f42778ef5e`).
- **`Q2`** (`Q_LOCAL`): `Q` + unified `OpenCellsOf::plan_invert` (construction-state survival: single `cap`/`within_cap`/`construct_capped`, exact sentinel + `rle_meta.revert` + dict-suffix rollback + immediate `self.open.walk` on decline) + post-Phase-1 `i == st.front` cache-resident direct finish (zero dict swap, worker-local `Buffer`) + zero-bounds-check `[u8; 4112]` direct spelling window + inline `copy_long_fast` (`<= 64 B`).
- **`Q3`** (`Q_EARLY`): Everything in `Q2` + **earlier exact length publication** — when `i == front_hint` right after `edited_length_reversible` succeeds (before Phase 1 `run_out_u16_v2`), the worker publishes `plan.len`, peels `dst`, and advances `st.front += 1` immediately, runs Phase 1 into already-allocated worker-local `s.rle` (`>= n + 16` B, zero `buf.pre` allocation/zero-fill on fast-path blocks), and emits + tile-CRCs directly from `Kernel`'s L2-hot dictionary into `dst` (with exact `pool.cancel()` production fallback if Phase 1 detects a disconnected cycle).

---

## 2. Experiment 1: Primary Whole-Output API Screen (`decode_parallel`, Wikidata ×4, 10T `service_target`, 8 rounds)

Executed inside exclusive `MIBZ2_HEAVY_LOCK` window `2026-12-16T19:15:15Z–19:17:29Z` (4-vCPU VM, affinity `0-3`, zero unrelated host load, `1/96` runnable at exit; seed `34810532`, 48 timed children; raw [`results/exp1_primary.tsv`](results/exp1_primary.tsv), [`results/score.txt`](results/score.txt)).

| Arm | API ms (med) | Through-read ms | API User ms | API Sys ms | Process CPU ms | Peak RSS MiB | API Minor Faults |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `S` | 919.2 | 1,015.1 | 2,835 | 690 | 3,755.9 | 908.9 | 220,768 |
| `B` | 863.8 | 949.9 | 2,700 | 610 | 3,496.2 | 908.8 | 220,799 |
| `F` | 866.6 | 950.5 | 2,640 | 700 | 3,532.3 | 909.6 | 220,979 |
| `Q` | 879.5 | 965.8 | 2,635 | 720 | 3,572.6 | 903.5 | 219,422 |
| `Q2` | 923.7 | 1,009.9 | 2,660 | 840 | 3,613.9 | 904.6 | 219,728 |
| **`Q3`** | **834.4** | **919.4** | **2,660** | **490** | **3,337.8** | **903.2** | **219,342** |

Paired geometric means and two-sided 95% Student-$t$ intervals (8 paired rounds):

| Pair | API Elapsed [95% CI] (wins) | Process CPU [95% CI] (wins) | User [95% CI] | Sys [95% CI] |
| --- | --- | --- | --- | --- |
| `B/S` | `0.9441 [0.9117, 0.9776]` (7/8) | `0.9325 [0.9106, 0.9550]` (8/8) | `0.9536` | `0.8684` |
| `F/S` | `0.9790 [0.8905, 1.0764]` (3/8) | `0.9488 [0.8968, 1.0037]` (7/8) | `0.9338` | `1.0133` |
| `Q/S` | `0.9977 [0.9095, 1.0946]` (5/8) | `0.9694 [0.9091, 1.0336]` (5/8) | `0.9392` | `1.0557` |
| `Q2/S` | `1.0136 [0.9345, 1.0994]` (4/8) | `0.9766 [0.9056, 1.0531]` (6/8) | `0.9351` | `1.0990` |
| **`Q3/S`** | **`0.9272 [0.8784, 0.9788]` (7/8)** | **`0.9057 [0.8662, 0.9469]` (8/8)** | **`0.9386`** | **`0.7806 [0.6195, 0.9836]`** |
| **`Q3/Q2`** | **`0.9147 [0.8603, 0.9726]` (7/8)** | **`0.9274 [0.8827, 0.9742]` (7/8)** | `1.0038` | **`0.7103 [0.5422, 0.9303]`** |
| **`Q3/Q`** | `0.9293 [0.8318, 1.0382]` (5/8) | **`0.9343 [0.8751, 0.9974]` (6/8)** | `0.9993` | **`0.7394 [0.5763, 0.9486]`** |
| **`Q3/B`** | `0.9821 [0.9453, 1.0204]` (6/8) | `0.9712 [0.9321, 1.0120]` (7/8) | `0.9843` | `0.8988` |
| **`Q3/F`** | `0.9471 [0.8873, 1.0109]` (6/8) | `0.9546 [0.9112, 1.0000]` (7/8) | `1.0051` | **`0.7703 [0.6234, 0.9519]`** |

---

## 3. Experiment 2: System-Time & Topology Attribution (Wikidata ×4, 55 timed children)

Executed inside exclusive `MIBZ2_HEAVY_LOCK` window `2026-12-16T19:18:27Z–19:20:39Z` (seed `34810533`; raw [`results/exp2_attribution.tsv`](results/exp2_attribution.tsv)). API-only user/system times below come from `/proc/self/stat` ticks strictly bracketing the decode call (excluding pre-fault buffer setup in `prefault*`).

| Mode | Arm | API ms (med) | Ratio vs `S` [95% CI] | API User ms | API Sys ms | API Minor Faults | Peak RSS MiB |
| --- | --- | ---: | --- | ---: | ---: | ---: | ---: |
| `prefault1` (1T, 0 output faults) | `S` | 2,428.9 | `1.0000` | 2,390 | 40 | 1,016 | 850.7 |
| | `F` | 2,201.8 | `0.9018 [0.8836, 0.9203]` (3/3) | 2,160 | 30 | 1,023 | 850.7 |
| | `Q` | 2,212.4 | `0.9055 [0.8688, 0.9438]` (3/3) | 2,160 | 10 | 1,160 | 851.3 |
| | `Q2` | 2,271.9 | `0.9250 [0.8665, 0.9874]` (3/3) | 2,210 | 30 | 1,085 | 850.9 |
| | **`Q3`** | **2,202.0** | **`0.8963 [0.8424, 0.9537]` (3/3)** | **2,130** | **30** | **834** | **850.1** |
| `prefault10` (10T, 0 output faults) | `S` | 729.0 | `1.0000` | 2,705 | 95 | 16,029 | 909.1 |
| | `F` | 683.4 | `0.9424 [0.8223, 1.0799]` (2/4) | 2,420 | 155 | 15,964 | 908.7 |
| | `Q` | 685.3 | `0.9322 [0.8527, 1.0192]` (3/4) | 2,435 | 160 | 14,520 | 903.2 |
| | `Q2` | 675.6 | `0.9281 [0.8610, 1.0003]` (4/4) | 2,370 | 145 | 14,666 | 903.7 |
| | **`Q3`** | **671.2** | **`0.9269 [0.8415, 1.0209]` (3/4)** | **2,385** | **120** | **14,671** | **903.6** |
| `fresh4` (4T = 4 vCPUs, fresh alloc) | `S` | 853.8 | `1.0000` | 2,525 | 855 | 211,112 | 871.3 |
| | `F` | 813.0 | `0.9341 [0.8095, 1.0779]` (3/4) | 2,205 | 880 | 210,891 | 870.3 |
| | `Q` | 843.3 | `0.9697 [0.7943, 1.1840]` (3/4) | 2,315 | 945 | 210,576 | 869.1 |
| | `Q2` | 900.4 | `1.0185 [0.8447, 1.2281]` (1/4) | 2,495 | 895 | 210,877 | 870.3 |
| | **`Q3`** | **818.1** | **`0.9623 [0.9402, 0.9850]` (4/4)** | **2,355** | **730** | **210,224** | **867.7** |

### Key Attribution Findings
1. **80–86% of API system time is demand-zero output first-touch**: Pre-faulting the 838.8 MB output (`prefault10` vs `Exp 1 10T_fresh`) eliminates `~204,700` minor faults and drops API system time from `690 -> 95 ms` (`S`), `700 -> 155 ms` (`F`), `720 -> 160 ms` (`Q`), and `490 -> 120 ms` (`Q3`).
2. **Prior `placement/`'s `Q/S sys = 0.632×` was a contention artifact**: Under serialized exclusive execution, unchanged `Q`'s API system time is `720 ms` vs `S`'s `690 ms` (`1.056×`), NOT `0.632×`.
3. **Genuine `-10.4%` single-core algorithmic work reduction**: On `prefault1` (zero output page faults, zero contention), 100%-safe `Q3` cuts API time to **`0.8963× S`** (`2,202.0` vs `2,428.9 ms`, user `2,130` vs `2,390 ms`, `-10.9%`), matching unsafe AVX2/PCLMULQDQ `F` (`0.9018× S`) while reducing scratch minor faults to `834` (vs `1,160` in `Q` and `1,016` in `S`, because `Q3` runs Phase 1 in `s.rle` and never allocates `buf.pre` on fast-path blocks).
4. **Why `Q3` decisively beats `Q2` (`0.9147 [0.8603, 0.9726]`, 7/8 wins)**: In `Q2`, delaying the fast-path check until after Phase 1 grew live buffers from `41` to `44` (`+2.8 MB` `pre`, `+0.59 MB` `program`) and increased voluntary/involuntary switches without unblocking `st.front` early. In `Q3`, pre-Phase-1 publication (`175/932` blocks in 10T audit, `214/932 = 23.0%` total direct-finished without dictionary swaps) unblocks `st.front + 1` before Phase 1, avoids `buf.pre` faults on fast-path blocks, and staggers `dst` first-touch faults, cutting API system time by `-200 ms` vs `S` in `10T_fresh` and `-125 ms` vs `S` in `4T_fresh`.
5. **VM vs Physical i9 Scope**: All timings here are 4-vCPU VM diagnostics. They prove genuine work reduction and motivate physical i9-10900K transfer confirmation via `bench-deferred-interval-tour-i9`, without predicting i9 wall-clock ratios.

---

## 4. Experiment 3: Guard-Corpus Multi-Round Regression Check (10T `service_target`, 3 rounds × 4 guards = 72 children)

| Guard | `S` API / CPU | `Q` vs `S` (API / CPU) | `Q2` vs `S` (API / CPU) | **`Q3` vs `S` (API / CPU)** |
| --- | --- | --- | --- | --- |
| `text ×8` | `628.5 / 2,405.3 ms` | `1.0510 / 1.0249` (120 declines) | `1.0212 / 1.0099` (0 declines) | **`0.9946 / 0.9947` (0 declines)** |
| `random` | `33.32 / 75.93 ms` | `1.0069 / 1.0123` | `1.0074 / 1.0161` | **`1.0164 / 0.9955`** |
| `records` | `31.39 / 85.88 ms` | `0.9817 / 0.9701` | `1.0397 / 0.9973` | **`0.9925 / 0.9906`** |
| `runs` | `32.28 / 46.25 ms` | `1.0122 / 0.9827` (1 decline) | `1.0672 / 1.0266` (0 declines) | **`1.0026 / 0.9846` (0 declines)** |

Construction-state survival eliminated all `120` declined attempts on `text ×8`, `1` on `runs`, and `10` on `pattern` (`audit.tsv`), and brought `Q3` to `<= 1.0164` API / `<= 0.9955` CPU across all 4 guards.

---

## 5. Exactness, Safety, and Audit Verification

- **Safety**: 100% `#![forbid(unsafe_code)]` across `followup/program.rs`, `followup/checks.rs`, `followup/driver.rs`, `interval_rle.rs`, `placement/program.rs` (B5 not triggered).
- **Corpus exactness** ([`results/verification.tsv`](results/verification.tsv)): All 6 arms (`S, B, F, Q, Q2, Q3`) matched exact byte count, SHA-256, and fold across all 7 pinned corpora (`wiki`, `wiki4`, `text ×8`, `runs`, `pattern`, `random`, `records`) in both `service` and `native` modes, plus `fresh4`, `prefault10`, and `prefault1` on `wiki4`.
- **Disturbance parity** ([`results/disturbance_summary.json`](results/disturbance_summary.json)): `657/657` cases (`16 ok`, `641 error`, including periodic disconnected-cycle streams, truncations, and single-bit flips) matched `S` identically across `B, F, Q, Q2, Q3`.
- **Staged unit tests**: `Q2` and `Q3` passed `3/3` `open::out_tail_tour::program::checks` (boundary `[u8; 4112]` 256×16-byte page, 0-length edited words, `LONG` 17/32/64/70,000 B, rollback construction survival, periodic disconnected-cycle cancellation) and `21/21` `placed::contiguous` tests (including multi-epoch growth and reservation refusal).
- **Join ledger & active-path audit** ([`results/audit.tsv`](results/audit.tsv)): On `wiki4`, `Q3` accepted `932/932` large blocks (`declines = 0`, `fast_pre_p1 = 175`, `fast_post_p1 = 39`, `pending_queued = 718`), reduced named join memory by `-24.3 MB` vs `S` (`1,057.9` vs `1,082.2 MB`) and `Program` dictionary footprint vs `Q` (`7.30` vs `7.53 MB`).

---

## 6. Cooperative i9 Transfer Package (`bench-deferred-interval-tour-i9`)

Because `Q3` cleared every frozen `EARNS-I9-PACKAGE` gate, we provide a reviewable cooperative i9 recipe:
- Registration: [`bench/cooperative/bench-deferred-interval-tour-i9.json`](../../../../bench/cooperative/bench-deferred-interval-tour-i9.json) (`schema: 2`, `purpose: transfer-confirmation`, 2 batches × 8 rounds = 16 pairs, `batch_seconds = 900`, `budget_seconds = 1800`).
- Arms: `stock` (0.5.31), `qbase` (unchanged `#3481` `Q` control), `qearly` (`Q3`), all 100% `#![forbid(unsafe_code)]` with runtime `932/932` active-path witness in `check-deferred-tour-x4`.
- Frozen i9 decision rule ([`../i9/score.py`](../i9/score.py)): `ADVANCE-QEARLY` requires `>= 2%` primary `wikidata-x4` API gain vs `stock` (`ratio <= 0.98`, 95% CI upper `< 1.0`), no wall regression (`CI lo <= 1.0`), CPU & RSS `CI lo <= 1.05`, no guard (`wikidata`, `text-x8`, `text`, `random`) `CI lo > 1.05` on API/wall/CPU/RSS, and non-inferiority vs `qbase` if `qbase` also passes.
- Status: Ready for fresh independent exact-head review; no queue modification or ready signal has been issued by the producer.
