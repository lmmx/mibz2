# Controlled Follow-Up: Attribution, Survival, Cache-Resident Finishing & Earlier Publication for Deferred Interval Tours

Prospectively registered 2026-12-16 before compiling or running any timed follow-up child.

## Relationship to #3481 (`placement/`)

This is a scientifically distinct follow-up inside `decoder-composition--bwt-interval-rle1-tilecrc-spell` (`#3481`). The prior `placement/` experiment at `21f42778ef5eeef6fceda4d684e145e2fdfe0939` (250 cumulative timed children, frozen verdict **HOLD**) is preserved untouched: no raw rows are re-scored, no noisy run is reinterpreted, and no unchanged rerun is performed.

The `placement/` experiment established that direct deferred spelling (`Q`) eliminated 838.8 MB of materialized pre-output on Wikidata ×4 (`932/932` large blocks), reduced named join workspace by 25.0 MB, cut median peak RSS by 6.4 MiB, and reduced API CPU to `0.844× [0.728, 0.977]` vs stock `S` (`system` time `0.632× [0.523, 0.764]`, 8/8 wins), but failed the API elapsed interval gate (`0.916× [0.744, 1.126]`) under heavy unserialized VM contention (`load1 = 21.6–34.1`, 19% cgroup share) and showed severe guard CPU regressions (`runs` 1.59× CPU, `text ×8` 120 declined attempts).

## Scientific Questions

1. **System-time attribution**: Under a serialized, low-contention exclusive lock window (`MIBZ2_HEAVY_LOCK`), how much of `Q` vs `S` system time and elapsed time is attributable to (a) demand-zero first-touch page-fault contention on the 838.8 MB destination (`decode_parallel` vs pre-faulted `try_decode_into`), (b) buffer-lifetime allocation faults (`buf.pre` + `Program` dictionaries), (c) mutex/futex/scheduler contention (`voluntary`/`involuntary` switches), and (d) pure user-mode algorithmic work reduction?
2. **VM quota / oversubscription vs physical scalability**: Contrast `1T` pre-faulted (pure single-core work), `4T` fresh (`attempt_budget` matched to this VM's 4 physical vCPUs, zero oversubscription), and `10T` fresh/pre-faulted (`Machine::service_target()` placement route matching the 10-core i9 target). Distinguish VM oversubscription effects from real algorithmic savings; never extrapolate VM elapsed ratios directly to physical i9 clocks.
3. **Construction-state survival on declined speculative placement**: Does a unified `OpenCellsOf::plan_invert` — checking `cap`/`within_cap` once, running `construct_capped` once, routing `None` straight to `fallback.invert_runs`, and rolling back edits + sentinels to run `self.open.walk` directly on `edited_length`/Phase-1 declines — eliminate double Open construction and eliminate `Q`'s guard regressions on `text ×8`, `runs`, `records`, and `random`?
4. **Cache-resident finishing worker & reduced pending/dictionary/writer overhead (`Q2`)**: Does keeping a worker-local `Buffer`, immediately finishing `i == st.front` on the planning worker without dictionary `Vec` swaps or `st.pending`/`st.free` transfers, hoisting a zero-bounds-check `[u8; 4112]` direct spelling window, and inlining `copy_long_fast` (`<= 64 B`) improve both elapsed time and workspace over unchanged `Q` in 100% safe Rust (`#![forbid(unsafe_code)]`)?
5. **Earlier exact length publication (`Q3`)**: Does publishing `plan.len` and advancing `st.front += 1` immediately after `edited_length` (before Phase 1 `run_out_u16_v2`) when `i == front_hint` — running Phase 1 in already-allocated worker-local `s.rle` with zero `buf.pre` allocation on fast-path blocks, and clean `pool.cancel()` production fallback on disconnected cycles — yield measurable further improvement over `Q2`?
6. **Strongest-competitor contrast**: Compare `Q2` and `Q3` against unchanged `S` (0.5.31 stock direct placement), `B` (`#3567` `B3_movups` / `SelfDesc16`, strongest safe-Rust spelling control), `F` (`#3491` `direct-spell-fused-clmul-settlement` `fused` arm, strongest current i9-queued 0.5.31 competitor using B5-audited AVX2/PCLMULQDQ/bounds-free chase), and unchanged `Q` (`#3481` `placement/` control).

## Matched Arms (Isolated Zero-Dispatch Fat-LTO Binaries)

All arms are built from exact `0.5.31` root sources (`git diff --exit-code 36f630fede3cc69cb7c5995becd1f69a59a372b8 -- src Cargo.toml Cargo.lock`) using pinned `rustc 1.99.1`, `-Copt-level=3 -Clto=fat -Ccodegen-units=1 -Cdebuginfo=line-tables-only`, `--cfg feature="out-scratch-flat"`, with zero edits to root `src/`, `Cargo.toml`, `Cargo.lock`, or `bench/workstation-queue.txt`.

| Arm | Safety | Description |
| --- | --- | --- |
| `S` | Safe (stock) | Unchanged 0.5.31 direct placement (`decode_parallel` / `placed::contiguous`). |
| `B` | `#![forbid(unsafe_code)]` | 0.5.31 direct placement + `#3567` `B3_movups` (`SelfDesc16`) spelling control. |
| `F` | B5-audited `unsafe` | 0.5.31 direct placement + `#3491` `fused` (`direct-spell-fused-clmul-settlement`, `candidate.patch` from `53f480d1c`). |
| `Q` | `#![forbid(unsafe_code)]` | Unchanged `#3481` `placement/` direct deferred tour control (`21f42778ef5e`). |
| `Q2` | `#![forbid(unsafe_code)]` | `Q` + construction-state survival (`plan_invert` + exact rollback + `walk`) + cache-resident direct finish (`i == st.front` zero-dict-swap + local `Buffer`) + `[u8; 4112]` zero-bounds-check direct speller + inline `copy_long_fast` (`<= 64 B`). |
| `Q3` | `#![forbid(unsafe_code)]` | `Q2` + earlier exact length publication (`i == front_hint` claims `dst` and advances `st.front` before Phase 1, running Phase 1 in worker-local `s.rle`, with exact `pool.cancel()` fallback on disconnected cycles). |

## Finite Frozen Timed-Child Budget (175 Children Total)

Every build and every timed measurement matrix executes under ONE exclusive acquisition of `MIBZ2_HEAVY_LOCK=/tmp/mibz2-antigravity-1001-heavy.lock` (`flock -x -w 900`) per matrix, recording UTC start/finish, CPU affinity, cgroup quota, available CPUs, load average, cgroup throttling, and exercised decoder path. No retries for performance; all rows retained.

1. **Experiment 1 — Primary Whole-Output API Screen (`exp1_primary.tsv`, seed `34810532`)**:
   - Workload: Wikidata ×4 (`47,419,732` B -> `838,800,784` B, SHA-256 `02949df2...`, fold `8821857777123572288`).
   - Route: Public `decode_parallel(input, 10)` under `Machine::service_target()` (10 workers, fresh demand-zero output allocation; all output faults charged to API).
   - Design: 6 arms (`S, B, F, Q, Q2, Q3`) × 8 seeded shuffled rounds = **48 timed children**.
2. **Experiment 2 — System-Time & Topology Attribution Matrix (`exp2_attribution.tsv`, seed `34810533`)**:
   - Workload: Wikidata ×4 (`838,800,784` B), 5 arms (`S, F, Q, Q2, Q3`).
   - Cell 2a (`10T_prefault`): `try_decode_into(..., 10)` into pre-faulted 838.8 MB buffer (`memset 0x55` before timer), 4 shuffled rounds = **20 children**.
   - Cell 2b (`4T_fresh`): `attempt_budget(..., 4)` matching VM's 4 physical vCPUs (fresh demand-zero), 4 shuffled rounds = **20 children**.
   - Cell 2c (`1T_prefault`): `try_decode_into(..., 1)` into pre-faulted buffer (pure single-core compute), 3 shuffled rounds = **15 children**.
   - Subtotal = **55 timed children**.
3. **Experiment 3 — Multi-Round Guard-Corpus Regression Screen (`exp3_guards.tsv`, seed `34810534`)**:
   - Workloads: `text ×8` (`127,002,912` B), `random` (`2,000,000` B), `records` (`2,400,000` B), `runs` (`10,000,235` B).
   - Route: Public `decode_parallel(input, 10)` under `Machine::service_target()`.
   - Design: 6 arms (`S, B, F, Q, Q2, Q3`) × 4 guards × 3 seeded shuffled rounds = **72 timed children**.

**Total budget: `48 + 55 + 72 = 175` timed children.**

## Frozen Mandatory Preflight & Decision Rules

### Mandatory Preflight (Before Any Timed Launch)
1. `#![forbid(unsafe_code)]` verified on all `Q2`/`Q3` code (zero `unsafe` introduced).
2. Exact SHA-256, byte count, fold, capacity, and placement width on all 7 corpora (`wiki`, `wiki4`, `text`, `runs`, `pattern`, `random`, `records`) across native and service modes for all 6 arms.
3. Full disturbance parity: 646 executions (`differential-small` + `differential`) matching stock byte digests and exact public `Error` (`kind`, `block`, `bit`) across all 6 arms, PLUS targeted unit tests covering:
   - `plan_invert` rollback after `edited_length` decline and after Phase-1 decline (verifying pristine `edges`/`inline16`/`lens`/`spelling` and byte-exact `walk`),
   - pre-Phase-1 `Q3` disconnected-cycle cancellation (`spirals::off_cycle_thick_strip_is_exact` / periodic inputs) matching exact stock output,
   - `[u8; 4112]` direct spelling window boundary cases (256 max-length-16 codes, 0-length edited words, `LONG` words <= 64 B and > 64 B, tail page < 4112 B),
   - multi-epoch `attempt` growth under `Q2` and `Q3`,
   - staged Rust test suite (`--lib open`, `placed::contiguous`, `tests/decode.rs`, `tests/pipelined.rs`, `tests/read_api.rs`).
4. Audit counters confirming `Q2`/`Q3` accept `932/932` Wikidata ×4 large blocks, report exact `fast_pre_p1` / `fast_post_p1` / `pending_queued` counts, and confirm `0` double constructions on `text ×8`, `runs`, and `pattern`.

### Frozen Promotion Criteria (Evaluated Independently for `Q2` and `Q3`)
Using paired geometric means and two-sided 95% Student-$t$ intervals over log ratios:
- **`DEVELOP-VM`**:
  1. Experiment 1 (`10T_fresh` API): point ratio `<= 0.95` vs `S`, upper 95% CI `< 1.00` vs `S`, point ratio `< 1.00` vs `B`, API CPU `< 1.00` vs `S`, and non-inferior to unchanged `Q` (API ratio `<= 1.00` vs `Q` or API CPU `<= 1.00` vs `Q`).
  2. Experiment 3 (guards, 3-round geometric mean): no guard corpus regresses `> 1.05` vs `S` on API elapsed or process CPU, AND `Q2`/`Q3` reduces guard CPU overhead relative to `Q` where `Q` previously paid double construction (`text ×8` / `runs`).
- **`EARNS-I9-PACKAGE`** (justifies preparing a reviewable cooperative i9 recipe `bench/cooperative/bench-deferred-interval-tour-i9.json` for fresh independent review; never self-certified or queued):
  1. Clears `DEVELOP-VM`.
  2. Experiment 2 demonstrates genuine algorithmic work reduction independent of VM oversubscription and first-touch contention: `1T_prefault` wall ratio `< 0.97` vs `S` AND `4T_fresh` API ratio `< 0.97` vs `S`.
  3. Competitive against `F` (`#3491` `fused`): either beats `F` on Experiment 1 API or Experiment 2 `10T_prefault`/`4T_fresh`, OR clears `<= 0.94` vs `S` in 100% `#![forbid(unsafe_code)]` while removing the 838.8 MB pre-output copy (offering an orthogonal safe-Rust mechanism worth physical i9 measurement alongside `F`).
- Otherwise: **HOLD** with complete attribution and zero retuning.
