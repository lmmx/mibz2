# `direct-plan-finish-split`: Multicore Scaling of `decode_parallel`

Investigation `decoder-composition--direct-plan-finish-split` (mechanisms `role-split-plan-finish-pool`, `temporal-plan-finish-phase-isolation`), base `29ce1ebc829a26a770188988df7dc0b1af9ec30c` (post-0.5.38 master). Research only: no `src/` edit on master, no heavy CI, no i9 dispatch, no release changes.

**Non-overlapping with live holds:** does not duplicate A2 (`#4104`/`#4109`), H81/b2v9/LB64 (`#4105`/`#4106`), `#3923`'s streaming scheduler, `#4102`'s fallback forward table, `ten-worker-l3-residency` (per-worker scratch < 2 MiB & same-worker handoff), or `fresh-output-pay-once`.

## Key Results

Full worker-count sweep reconciliation and stage breakdown: [RECONCILIATION.md](RECONCILIATION.md). Machine-readable summary: [findings.tsv](findings.tsv). Frozen protocol: [PROTOCOL.md](PROTOCOL.md). Qualification plan: [PLAN_I9.md](PLAN_I9.md).

1. **Why `decode_parallel` sits at 125.77 ms (9.61 busy cores) instead of 83.88 ms on i9-10900K Wikidata x4:**
   - **Turbo drop (`-7.2%` clock):** `5.326 GHz` (1T) → `4.943 GHz` (10T), adding ~+7.8% wall at constant cycles.
   - **Super-additive L3 + write-allocate cliff:** `pool-concurrency-sweep` shows `+96.0 core-ms` / `+0.515 GB DRAM` from 7 → 9 workers at matched concurrency (~4.9 active). Our deterministic Callgrind simulation at exact i9-10900K L3 geometry (`20 MiB, 20-way, 64 B`) independently reproduces it: steady-state LL misses (blocks 60..120, init canceled) jump **+11.2%** from `homo:7` (`522.3k`, `1.281 B/B`) to `homo:10` (`580.8k`, `1.424 B/B`), while `homo:6` (`523.9k`, `1.285 B/B`) is flat with `homo:7`.
   - **Stage-level concurrency growth (`stage-counters-i9`):** `wiring` `+80.8%` cycles (BE% `12.7% → 48.2%`, IPC `1.65 → 1.02`), `chase_or_walk` `+9.5%` (BE% `60.2%`), `induction` `+15.9%`, `pass1` `+6.4%`, `mtf_rle2` `+10.0%`, `huffman_scan` `+3.8%` (scales cleanly), and `spelling+rle1+crc` **2,499M cycles** (IPC 1.06, 40.5% BE%).
   - **Idle SMT ceiling:** `src/placed/contiguous.rs:24` caps `MAX_WORKERS = 10`, so `T=12/16/20` all execute identically (`126.02` vs `125.77 ms` on x4; `36.7–36.9 ms` on x1). Prior 20T pooled run (`#3296`) regressed to `192.89 ms` (RSS `1.709×`) because it ran **19 full `OpenCells` decoders**.
   - **Fixed serial/idle residual:** v0.5.31 → v0.5.38 slope is `9.48` busy cores; ~`4.85 ms` remains outside pure core-ms (`cost-planner` already proved FIFO tail is only 0.65–0.82 ms; global LPT ceiling +0.39%).

2. **Exact `29ce1ebc` per-block telemetry (`results/wd-x4-blocks.csv`):**
   - `1,724` blocks (`932` Open `Program` = 99.996% of 838,800,784 B; `792` tiny/fallback = 35,568 B).
   - `budget_cap = 962.3 MB` (+123.5 MB / +14.7% virtual overestimate).
   - Buffered `Program`+tape for all 1,724 blocks = **`311.99 MiB`** (`59.09 MiB` heap + `252.90 MiB` tape; **0.372 B/B** of output).
   - Clean (min-of-4-copies, stripping shared-VM CFS preemption) `Plan:Finish` split = `1,520.9 : 350.7 ms` (`81.3 : 18.7`; i9 fresh-output ratio is closer to `58:42`–`66:34` because of cold write-allocate + fault cost).
   - Cross-worker `Plan → Finish` handoff in shipped `base` at `W=4`: **1,063 / 1,724 (61.66%)**, `peak_pending = 15`.

3. **Design Verdicts:**
   - **`wave(K)` (bounded alternating Plan/Finish waves):** **STOP.** L3-resident `K=40` (`7.2 MiB`) pays **`+37–40 ms` barrier tax**; `K=64` (`11.6 MiB`) pays `+25–28 ms`; Callgrind `wave:10:20` adds `+9.9%` LL misses.
   - **`two_phase` (whole-input Plan-all → exact alloc → Finish-all):** **STOP.** Double-killed: Callgrind steady-state LL misses jump **`+34.1%`** (`778.9k`, `1.910 B/B`, projecting `+408 MB/x4` extra DRAM), VM fresh-process adds **`+77,868` minor faults (`+304 MiB`)**, **`+375 ms` (`+14.5%`) CPU**, and **`+35–43 MiB` RSS**. (Within Phase 2 alone, `contiguous` beat `atomic` by ~4% CPU — good insight, insufficient to pay for `+312 MiB` buffering.)
   - **`role_split(P, F)` at fixed `P+F=10`:** **STOP** (`strict`). Mismatch between `Plan` and `Finish` across `58:42`–`81:19` pushes `6P+4F` to `128–164 ms`, `7P+3F` to `137–170 ms`, `8P+2F` to `125–255 ms`.
   - **`fused_scan` (single `std::thread::scope` for `candidates()` + `epoch()`):** **MINOR_HYGIENE** (`~0.2–0.5 ms` expected on i9, below 2% standalone gate).
   - **`role_split(10P, F_smt)` ([`candidate_smt.rs`](candidate_smt.rs), `#![forbid(unsafe_code)]`, dual `Condvar`s, `elastic` fallback):** **ADVANCE_FOR_I9_SCREEN.** Keeps **`OpenCells` = 10** (`+1.0 MiB` RSS vs `base` on VM, zero `#3296` blowup), offloads lightweight streaming `Finish` (`Program::emit` + `crc`) onto `4–8` otherwise-idle SMT siblings on the 10C/20T i9-10900K. Pre-SMT discrete-event floor at `10P+6F` is **`81.6–98.9 ms`** (break-even SMT contention tax `α_smt = 1.27×–1.54×` vs `125.77 ms`). **Caveat:** this 4-vCPU VM has no SMT, so `α_smt` is unmeasured here; do not claim an i9 speedup until [PLAN_I9.md](PLAN_I9.md) runs.

## Verification & Stress Cases

- `split_driver verify wikidata.bz2`: **15/15 arms byte-exact** (209,700,196 B, FNV64 `7e03818a3b10adaa`).
- `split_driver stress`: **7/7 synthetic stress corpora** (`text_2m_9`, `text_2m_1`, `records_2m_9`, `random_1m_9`, `runs_2m_9`, `pattern_2m_1`, `multistream`) + malformed (`empty`, `header_only`, `trunc_1`, `trunc_half`, 3× bit-flip corrupt) + `mem_cap` refusal: **all OK**.
- `bench_vm.py` on `wikidata-x4.bz2` (6 rotated rounds, fresh process): exact parity across all 9 arms (838,800,784 B, FNV64 `f55c7b77f4962d85`).
- `candidate_smt.rs` compiles cleanly (`cargo check --locked --lib`, `#![forbid(unsafe_code)]`, zero errors, zero warnings).

## Reproduce

```sh
python3 research/composition-probes/direct-plan-finish-split/stage.py /tmp/staged-probe
cargo build --manifest-path /tmp/staged-probe/Cargo.toml --locked --release --example split_driver
/tmp/staged-probe/target/release/examples/split_driver verify /path/to/wikidata.bz2
/tmp/staged-probe/target/release/examples/split_driver stress /tmp/stress
/tmp/staged-probe/target/release/examples/split_driver blocks /path/to/wikidata-x4.bz2 results/wd-x4-blocks.csv
python3 research/composition-probes/direct-plan-finish-split/bench_vm.py \
  /tmp/staged-probe/target/release/examples/split_driver /path/to/wikidata-x4.bz2 \
  --workers 4 --rounds 6 \
  --arms base,fused,split_strict_3_1,split_elastic_3_1,split_smt:2,wave:64,tp_contig_drop,tp_atomic_drop,tp_lpt_drop \
  --out results/vm-x4-w4.jsonl
```
