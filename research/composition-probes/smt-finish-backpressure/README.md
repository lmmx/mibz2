# `smt-finish-backpressure`: Protocol, Residency & Priced SMT-Contention Model (`10P + F`, 14–20T)

Investigation `decoder-composition--smt-finish-backpressure` (base `bfa29cfd1ed54bc47b1376b6f72c2fbd9b8522b0`; draws read-only on `research/direct-plan-finish-split` @ `0d055ac5798d815749a3bc34a2e9dde37f2a84e8`).

- **Distinct scope:** 14–20 logical-thread Finish-only SMT helper frontier on `i9-10900K` (10 full `Open` `Decoder` workers + 4–10 zero-`Decoder` Finish helpers). **Not** the primary 10-worker 83.88 ms objective, **not** overlapping held `decoder-composition--idle-smt-finish` (`research/composition-probes/idle-smt-finish/`, `direct-pool-lifecycle`, `program-emit-tile-size`), and **not** resurrecting `#3296`'s 19-`OpenCells` blowup (192.89 ms, 1.709× RSS).
- **No CPU-model-specific production dispatch.** Research candidate lives strictly in this directory and stages out-of-tree via [`stage_bp.py`](stage_bp.py).
- **VM caveat:** Local Rust verification ran on a 4-vCPU non-SMT VM. **No i9-10900K wall speedup is claimed here.**

## Summary of Key Findings

### 1. Audit of `candidate_smt.rs` (`0d055ac5`) — 6 Concrete Protocol Defects
1. **Terminal `finish_cv` wakeup deadlock (reproduced deterministically!):** `take_finish` notifies `finish_cv.notify_one()` only when `st.pending.get(st.front).is_some_and(Option::is_some)`. When the last block is peeled (`st.front == st.pending.len()`), `F - 1` sleeping helpers hang forever. Standalone reproducer: [`repro_terminal_deadlock.rs`](repro_terminal_deadlock.rs) (`bug` hangs past 2 s timeout; `fixed` exits immediately).
2. **Silent thread-spawn failure deadlock:** `spawn_scoped(...).ok()` ignores errors without calling `cancel()`, leaving the caller parked in `finish_cv.wait`.
3. **Unrecycled elastic Finish wakeup:** `run_plan`'s `Work::Finish` arm wakes `plan_cv` before returning `buf` to `st.free` and never wakes after `st.free.push(buf)`, driving extra `878.9 KiB` `Buffer` allocations.
4. **Multi-epoch output growth restart:** `st.need != 0` discards all completed work and restarts via `budget::attempt_budget`.
5. **Unbounded byte residency under block-count `window = 40`:** Real `wd-x4-blocks.csv` shows every reused `Buffer` retains **`878.9 KiB` `pre_cap`** (3.16× the mean Open `tape` of `277.8 KiB`) — **even for the 792 tiny blocks (45.9% of `wikidata-x4`, median 22 B, max 1,183 B)!**
6. **2-lock / unguarded-wakeup overhead & cross-core `Buffer` ping-pong:** Global `Mutex` acquired twice/block on Finish, unguarded `notify_*`, and FIFO reuse across cores.

### 2. Event-Driven Per-Core-Pair SMT Replay (`replay_smt.py`, [`results/replay-results.json`](results/replay-results.json))

**Critical correction to `PLAN_I9.md`'s `α_smt`:** `PLAN_I9.md` applied `α_smt = 1.25×` *only* to `Plan` while leaving `Finish` uncontended (`1.00×`), which implicitly assumes aggregate SMT efficiency **`E_smt = 1/1.25 + 1/1.00 = 1.80`**. Under realistic per-core-pair contention (`E_smt = 1/β_P + 1/β_F`):

- **Falsification frontier (`10P+10F`, `SiblingLocal`, `byte_cap=6 MiB`, `detach_tiny=4 KiB`, mid cost band, symmetric `β_P = β_F = 2/E_smt`):**
  - `A_58_42` (700P/509F): break-even **`1.099`**, 2% **`1.130`**, 5% **`1.175`**
  - `V0533_64_36` (770P/439F): break-even **`1.119`**, 2% **`1.165`**, 5% **`1.227`**
  - `B_66_34` (800P/409F): break-even **`1.134`**, 2% **`1.176`**, 5% **`1.243`**
  - `C_81_19` (980P/229F): break-even **`1.308`**, 2% **`1.419`**, 5% **`1.614`** (`FALSIFIED_LIKELY` if Plan stays 81%!)
- **Protocol traffic & residency savings (B_66_34, `β_P = β_F = 1.25`):**
  - `orig_w40_global_fifo_2lock` (`6F`): `ovh=4.77 ms`, `xfer=284.0 MiB`, `rfo=272.0 MiB` (`556.0 MiB` total), `alloc=49`, `pre_cap=42.1 MiB`, `locks=6,896`, `wakes=3,440`.
  - `bp_byte6M_sib_10F_det4K` (`10F`): `ovh=2.01 ms`, `xfer=174.2 MiB`, **`rfo=12.6 MiB`** (`186.8 MiB`, **-66.4%**), **`alloc=28` (-42.9%)**, **`pre_cap=24.0 MiB` (-43.0%)**, `locks=5,187`, `wakes=438`.
  - `bp_byte6M_sib_10F_batch` (`10F`, batch peel to sibling mailboxes): `xfer=117.4 MiB`, `rfo=11.8 MiB` (**`129.2 MiB`, -76.8%** vs orig).
- **Cost-band uncertainty (`V0533_64_36`, `E_smt=1.20`, low / mid / high):**
  - `orig_6F_w40_fifo`: `118.1 / 124.2 / 134.5 ms`
  - `bp_10F_6M_sib`: **`117.0 / 121.0 / 127.0 ms`** (-7.5 ms at high band!)
- **Unpinned CFS mis-pairing cliff (`B_66_34`, `10P+6F`, `β_P=1.15, β_F=1.60`):**
  - `p_mis=0.0` (pinned): **`110.0 ms` (`0.875×`)**
  - `p_mis=0.2`: `121.7 ms` (`0.968×`)
  - **`p_mis=0.3`: `127.6 ms` (`1.014×`, slower than `125.77 ms`!)**
  - `p_mis=0.5`: `140.2 ms` (`1.114×`)
  - Explicit sibling affinity is therefore **mandatory** for any valid physical test or future adoption.

### 3. Safe Exact Prototype (`candidate_bp.rs`, `#![forbid(unsafe_code)]`, 0 warnings)
All six protocol defects fixed, **no early-length CRC bypass** (`finish` verifies every block CRC; `valid()` verifies bit-order, level, end, combined CRC):
- **252/252** synthetic parity runs exact (`7` corpora × `F ∈ {1,2,4,6,8,10}` × `3` topologies × `elastic`/`strict`, zero fallback).
- **Multi-epoch forced output growth:** `repetitive_4m_9` (`reserve=256 KiB`) -> `2` epochs (`1` plan / `1` finish); `text_5m_9` (`reserve=512 KiB`) -> `3` epochs (`6` plan / `6` finish) — **zero re-planned blocks**.
- **Single block > `byte_budget` (`1 KiB`, `slot_cap=2`):** completes cleanly (`head`-always-admitted progress guarantee).
- **8/8 malformed/CRC/false-magic cases:** refuse directly and match `decode_parallel` error identically.
- **Spawn failure (`0..8`) & Plan/Finish panic injection (including elastic-Plan Finish panic):** unwind cleanly, zero hangs.
- **200/200 randomized stress runs** (`F=2..10`, random `byte_budget`, `slot_cap`, topology, `elastic`, `tail_stop`, `piggyback`, `waiter_guard`, `inline_tiny`, `detach_tiny`): deadlock-free & byte-exact.
- **VM protocol telemetry (`big_mixed`, 4× mixed tiny+900KB, non-SMT counters only):**
  - `fifo_2lock_no_wg_w40`: `locks=517`, `wakes=603`, `alloc=42`, `sameC=21/86 (24.4%)`, `pkPreM=47.69 MiB`
  - `sib_pb_wg_4M_det4K`: `locks=403 (-22.1%)`, `wakes=174 (-71.1%)`, `alloc=16 (-61.9%)`, **`sameC=82/112 (73.2%)`**, **`pkPreM=19.10 MiB (-60.0%)`**
  - `sib_pb_wg_2M_det4K`: **`alloc=8 (-81.0%)`**, **`sameC=91/120 (75.8%)`**, **`pkPreM=10.41 MiB (-78.2%)`**

## Reproduce

```sh
# 1. Deterministic terminal-wakeup deadlock reproducer
rustc -O research/composition-probes/smt-finish-backpressure/repro_terminal_deadlock.rs -o /tmp/repro_deadlock
timeout 2 /tmp/repro_deadlock bug    # exit 124 (DEADLOCK)
timeout 2 /tmp/repro_deadlock fixed  # exit 0

# 2. Event-driven per-core-pair SMT replay
python3 research/composition-probes/smt-finish-backpressure/replay_smt.py \
  --out research/composition-probes/smt-finish-backpressure/results/replay-results.json

# 3. Out-of-tree Rust build & full verification suite
python3 research/composition-probes/smt-finish-backpressure/stage_bp.py /tmp/bp-probe
cargo build --manifest-path /tmp/bp-probe/Cargo.toml --locked --release --example bp_driver
/tmp/bp-probe/target/release/examples/bp_driver
```

## Minimal Frozen i9 Qualification Proposal

See [`QUALIFICATION_I9.md`](QUALIFICATION_I9.md) — **5 arms × 12 paired rotated rounds (~10–12 min, NOT queued, NOT dispatched)** comparing `base_shipped`, `base_10p`, `bp_10p6f_sib`, `bp_10p10f_sib`, and `bp_10p10f_unpin` to measure true `E_smt_meas = 1/β_P + 1/β_F` and confirm whether Comet Lake crosses the falsification frontier.
