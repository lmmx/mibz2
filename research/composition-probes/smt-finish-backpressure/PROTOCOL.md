# Protocol: `decoder-composition--smt-finish-backpressure`

Frozen on base `bfa29cfd1ed54bc47b1376b6f72c2fbd9b8522b0` (drawing on `research/direct-plan-finish-split` @ `0d055ac5798d815749a3bc34a2e9dde37f2a84e8`, read-only) **before** running the event-driven SMT replay, the Rust deadlock reproducer, or any VM protocol measurements.

## 1. Distinct Scope & Non-Overlap

- **Target frontier:** 14–20 logical threads on `i9-10900K` (10 physical cores / 20 hardware threads) using **10 full `Open` `Decoder` planning workers** + **4–10 zero-`Decoder` Finish-only helpers** on otherwise idle SMT siblings.
- **Explicitly distinct from:**
  - The primary **10-worker 83.88 ms** objective (`#4104`, `#4105`/`#4106`, stage-pool work).
  - The actively held `decoder-composition--idle-smt-finish` investigation (mechanisms `idle-smt-finish-offload`, `direct-pool-lifecycle`, `program-emit-tile-size`; path `research/composition-probes/idle-smt-finish/`).
  - Full extra `OpenCells` workers (`#3296`, `pool-osf-vs-shipped`: 192.89 ms, 1.709× RSS at 20T — **never resurrected**).
  - The 4-thread streaming-reader runt-exemption claim `decoder-composition--small-block-window` (STOP, narrowly).
- **No CPU-model-specific production dispatch:** Everything lives under `research/composition-probes/smt-finish-backpressure/` and is staged out-of-tree via `stage_bp.py` into a temporary `git archive` copy.

## 2. Specific Protocol Questions Investigated

Audit of `candidate_smt.rs` (`0d055ac5798d815749a3bc34a2e9dde37f2a84e8`) surfaced six concrete protocol, liveness, residency, and multi-epoch defects:

1. **Terminal `finish_cv` wakeup deadlock:** `take_finish` notifies `finish_cv.notify_one()` only when `st.pending.get(st.front).is_some_and(Option::is_some)`. When the last block (`len - 1`) is peeled, `st.front == st.pending.len()`, leaving every other sleeping Finish helper blocked forever.
2. **Silent thread-spawn failure deadlock:** `spawn_scoped(...).ok()` ignores spawn errors without calling `cancel()`. If Plan spawns fail, the caller in `run_finish()` waits on `finish_cv` forever.
3. **Unrecycled elastic Finish wakeup:** In `run_plan`'s `Work::Finish` arm, `plan_cv.notify_one()` fires *before* `buf.finish()` pushes `buf` to `st.free`, and pushing `buf` never notifies `plan_cv` — triggering extra `Buffer` heap allocations (`pre_cap` hits **878.9 KiB** per buffer on Wikidata even for 22-byte blocks).
4. **Multi-epoch output growth restart:** On `st.need != 0`, `candidate_smt.rs` drops all completed work and restarts via `budget::attempt_budget(data, p_req, MAX_OUTPUT)` instead of carrying `State` across growth epochs.
5. **Unbounded byte residency under block-count window:** `window = 40` blocks ignores bytes (`Program` heap + `tape` mean 342.7 KiB, max 567.9 KiB per Open block; `pre_cap` 878.9 KiB per allocated `Buffer`). A byte-budgeted window (`W_bytes`, always admitting head `st.next == st.front`) bounds live L3 residency directly and prevents tiny blocks (792/1,724 = 45.9% on `wikidata-x4`) from consuming window slots.
6. **Lock/futex overhead & cross-core `Buffer` ping-pong:** `candidate_smt.rs` takes the global `Mutex` twice per block on the Finish side (`take_finish` + `free.push`) and always notifies without tracking waiter counts. Comparing:
   - `global_fifo` vs `global_lifo` vs `piggyback_lifo` (return previous `Buffer` inside `take_finish`),
   - waiter-guarded notifications (`plan_waiters`, `finish_waiters`),
   - `sibling_local` (preferred per-core handoff slot + per-core `Buffer` recycle to keep `342.7 KiB` `Program+tape` warm in the same physical core's L2, stealing only when sibling is busy),
   - `inline_tiny` (finish `<= 4 KiB` blocks inline on `Plan` only when `i == st.front`, zero cross-core handoff, full CRC verified).

## 3. Event-Driven Per-Core-Pair SMT Replay & Priced Model (Frozen)

Inputs: exact ordered block sequence from `0d055ac5798d815749a3bc34a2e9dde37f2a84e8:research/composition-probes/direct-plan-finish-split/results/wd-x4-blocks.csv` (1,724 blocks; 932 Open = 99.996% of 838,800,784 B; 792 tiny = 35,568 B).

### Plan:Finish Scenarios (anchored to v0.5.38 `1,209.2` core-ms / `125.77 ms` measured)

| Scenario | Plan (core-ms) | Finish (core-ms) | Plan:Finish | Rationale |
|---|---:|---:|---|---|
| `A_58_42` | 700.0 | 509.2 | 57.9 : 42.1 | Aggressive post-#3940 Plan reduction |
| `V0533_64_36` | 770.0 | 439.2 | 63.7 : 36.3 | Exact `stage-counters-i9` v0.5.33 ratio (`888:505`) scaled to `1,209.2` |
| `B_66_34` | 800.0 | 409.2 | 66.2 : 33.8 | Central post-v0.5.38 estimate |
| `C_81_19` | 980.0 | 229.2 | 81.0 : 19.0 | Conservative VM clean ratio bound |

### Per-Core-Pair Execution Rate Model

Each of the 10 physical cores holds two logical slots `(Plan_slot, Finish_slot)`:
- Solo `Plan`: rate `1.0`.
- Solo `Finish`: rate `1.0`.
- Co-running `Plan + Finish` on the same physical core: rates `(1 / β_P, 1 / β_F)`, so aggregate SMT throughput is `E_smt = 1/β_P + 1/β_F`.
  - `E_smt = 1.00`: zero SMT benefit (pure time-slicing).
  - `E_smt = 1.15–1.35`: realistic Comet Lake range for mixed random-chase (`Plan`) + streaming-emit (`Finish`).
  - Asymmetric split parameterized by `s_P` (fraction of SMT interference borne by `Plan`): `β_P = 1 + δ * s_P`, `β_F = 1 + δ * (1 - s_P)`, solved numerically for target `E_smt`. Primary sweep uses balanced slowdown (`β_P = β_F = 2/E_smt`, i.e., `E_smt = 2/α`) plus asymmetric sensitivity (`β_P = 1.10, 1.20, 1.30` with `β_F` swept) — explicitly capturing the archived i9 observation of `+6.0..+11.9%` SMT worker inflation (`frontier/DECODER.md:67`).
- Unpinned CFS mis-pairing control: fraction `p_mis` of active `Plan` workers collide `P+P` on one physical core (rate `1/β_PP` each, `β_PP ∈ {1.6, 1.8, 2.0}`), leaving another core without a `Plan` worker.

### Priced Extra Overheads (Low / Mid / High Uncertainty Bands)

All prices charged explicitly per event and reported separately from hypothetical freed compute:

| Cost item | Low | Mid | High | Basis |
|---|---:|---:|---:|---|
| Cross-core `Program+tape` read transfer (`c_xfer`, ns / 64 B line) | 0.25 | 0.55 | 1.00 | L3 ring-bus hit vs congested snoop (~110–60 GB/s effective / 10 cores) |
| Cross-core `Buffer` recycle dirty-line RFO (`c_rfo`, ns / 64 B line) | 0.15 | 0.40 | 0.80 | Dirty write-back/invalidate when recycled to different core |
| Per-lock global `Mutex` op (`c_lock`, µs) | 0.15 | 0.40 | 1.00 | Uncontended atomic + light contention at 16–20 threads |
| Per-`futex_wake` syscall (`c_wake`, µs) | 0.80 | 2.00 | 4.50 | Kernel wake + IPI latency on Linux |
| Cold `Buffer` alloc/fault (`c_alloc`, µs per extra alloc beyond `P`) | 15 | 40 | 80 | ~220 minor-fault/zero pages for 878.9 KiB `pre_cap` |
| Excess L3 residency tax (`c_l3`, % wall per MiB live > 10 MiB) | 0.0% | 0.4% | 1.0% | Shared 20 MiB L3 competing with 10 `OpenCells` decoders |
| Serial/fixed residual (`t_fixed`, ms) | 2.4 | 4.85 | 6.5 | `magic_scan` (~2.4 ms) + spawn/join/drop residual (`reconciliation`) |

## 4. Safety, Exactness & Falsification Criteria

### Rust Protocol (`candidate_bp.rs`, `#![forbid(unsafe_code)]`)
Must pass 100% of:
1. Deterministic proof that `0d055ac5`'s `candidate_smt.rs` deadlocks on terminal wakeup (run under external timeout).
2. Byte-exact and SHA-256/FNV-64 parity vs `mibz2::decode_parallel` on all synthetic corpora (`text`, `records`, `random`, `runs`, `pattern`, `multistream`, `-1`/`-5`/`-9`, mixed tiny+900KB).
3. **No early-length CRC bypass:** every block CRC checked in `finish`, combined CRC and bit-order chain verified by `valid()`.
4. **Multi-epoch forced output growth** (2, 3, 5+ epochs): `epochs > 1`, zero re-planned blocks, exact output bytes.
5. **Single block > `byte_budget`:** completes without deadlock.
6. **Cancellation / panic injection** in `Plan` and `Finish`: clean unwind, no hang, no leaked references.
7. **Spawn failure injection:** clean `cancel()` and `None` return, no hang.
8. **Malformed inputs:** empty, header-only, truncated, corrupt block CRC, corrupt combined CRC, trailing false magic, invalid level -> exact error parity with `mibz2::decode_parallel`.

### Analytical Falsification Thresholds
For every `(F, policy, topology, scenario)`, report minimum required aggregate SMT efficiency `E_smt*` (and equivalent symmetric `α* = 2/E_smt*`) to reach:
- Break-even: `≤ 125.77 ms` (`1.00×`)
- Follow-up: `≤ 123.25 ms` (`0.98×`)
- Promotion: `≤ 119.48 ms` (`0.95×`)

If required `E_smt* > 1.35` (or if mid-band priced cost exceeds savings at `E_smt = 1.25`), that configuration is marked **FALSIFIED_LIKELY** before spending any i9 machine time.
