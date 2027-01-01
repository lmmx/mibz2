# Exact-Head Handoff: `research/inmem-lent-delivery`

- **Status:** Ready for **independent review** (NOT queued on i9; `bench/workstation-queue.txt` untouched).
- **Base commit:** `f08bbb9ce5a356815563b69ca782af39efb44417` (`origin/master`; `src/` and `Cargo.toml` identical to published tag `v0.5.42`).
- **Scope:** In-memory `Read` and lent-buffer APIs (`BzReader::parallel_in_memory`, `pooled::par_fused::decode_into`). Explicitly excludes C4 fresh whole output (`decode_parallel`) and `#4233` ordinary streaming (`StreamDecoder`).
- **Code diff:** `src/open.rs` (+78 lines) and `src/pooled/par_fused.rs` (`#![forbid(unsafe_code)]`). **Zero new `unsafe`.**

## 60-Minute Assessment Verdict: **ADVANCE TO INDEPENDENT REVIEW**

The selected general delivery/ownership mechanism (**joined-front + safe `invert_ranks_with_words` + shared LIFO scratch `Shelf` + single-generation scan+decode workers + fused `recycle_and_take` + lock-free `small_blocks` + counted targeted wakeups**) shows:

- **Prospective ≥10% throughput gain on i9-10900K (conservative, zero unproved L3 bonus):** `lent+hash` `7.936 → ~8.98 GB/s` (**+13.1%**); `lent` (`step_by(64)`) `8.053 → ~9.18 GB/s` (**+14.0%**). With partial L3 relief on `driver`/`Read` copy, `lent+hash` reaches **~9.4–9.6 GB/s (+18–20%)** and `Read+hash` **~9.2 GB/s (+36%)**.
- **Counter-backed Cachegrind proof (`D`, 4T, `wd-dist-8b`, 16 MiB LL):** `Ir` **−19.6%** (`112.03M → 90.12M`, beating `direct-warm` `91.70M`), `Bcm` **−15.0%**, `DLmw` **−32.5%** (`230.9k → 155.8k`, **−35.8%** vs `direct-warm` `242.7k`).
- **Paired VM 4T D & J results:** `wikidata-x4` **0.8265 / 0.8703** (`lent-hash`), **0.8564 / 0.8015** (`lent-end`), **0.8599 / 0.8107** (`read4m-hash`); `wd-dist-1724b` **0.7771 / 0.7804** (CPU −21.6%, RSS `240.8→240.8 MiB`); `wikidata` 1T/2T/4T **0.785–0.883×**; **zero** breadth guardrail corpus regresses >3% in both D and J layouts; flat peak RSS (`91.5→91.6 MiB` on x4, `63.4→60.8 MiB` on `onebyte`).

## Checklist for Independent Reviewer

1. **Safety & invariants:**
   - Verify `src/pooled/par_fused.rs` keeps `#![forbid(unsafe_code)]`.
   - Verify `src/open.rs`'s `run_ranks_with_words` / `invert_ranks_with_words` introduce zero `unsafe` and leave `b.syms` intact on constructor refusal (`None`).
   - Verify `Front::read` error handling falls through cleanly to `block::read_item_compact_with_scratch` (no pool abort on false magics shortening `until`), and `until.saturating_sub(bit) < joined::FULL` skips `Front` on small compressed blocks (`runs`, `pattern`, `onebyte`, tiny blocks).
   - Verify single-generation `ScanState` / `AbortGuard` / `halt()` cannot hang or leak threads on early drop, failed spawn, `MAX_BLOCKS` overflow, or panicking `AsRef<[u8]>`.
2. **Known caveats / open questions for i9 validation (do NOT skip):**
   - `wd-dist-2b` D showed 1.34× [1.03, 1.76] (`3.49 → 5.20 ms`, CPU 5→10 ms) vs J 0.88× (`5.34 → 5.06 ms`); verify small-block latency on i9.
   - `wd-dist-431b` peak RSS rose `113.5 → 123.6 MiB` (J) / `119.0 → 142.4 MiB` (D) due to `Shelf` scratch buffers (`queues` + `words`); `wikidata-x4` (91.6 MiB) and `wd-dist-1724b` (240.8 MiB) were completely flat because decoded `ready_bytes` dominates; **check 10T i9 RSS and `uncore_imc` / `driver` IPC** (`0.117` in `v0.5.42` `calibration.json`!).
   - `WINDOW_PER_CORE=4`, `READY_BYTE_CAP=32 MiB`, `floor=cores+4` stayed unchanged because tightening caps regressed the 4-core VM (+9% to +50%, Counterexample 4); if i9 `driver` IPC remains low, test `READY_BYTE_CAP` specifically on the physical 20 MiB L3 i9.
   - `onebyte.bz2` / `runs.bz2` still do fresh >4 MiB alloc/fault on 46 MiB blocks because `MAX_POOLED_CAP = 4 MiB` (intentional bounded-RAM invariant).
3. **Proposed next step (only AFTER independent review):**
   - Register a clean paired physical i9-10900K qualification comparing `v0.5.42` (`f08bbb9c`) vs this branch across `D` and `J` layouts, 10T pinned and unpinned (plus 1/2/4T low-thread checks), `wikidata` x1/x4, `wikidata-distinct`, small 1–8 block inputs, and all 6 breadth guardrails (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`), recording `driver` IPC / `LLC-load-misses` alongside `lent` (`fill_buf`) and `Read` (4 MiB & 64 KiB) wall time and peak RSS.

## Verification Gates Run
- `cargo test --release --tests` — **PASS** (all integration tests, including `read_api`, `reader_panic`, `lazy_workers`, `pipelined`, `service`, `service_default`, `mtf_checkpoints`, `mtf_kernels`).
- `cargo test --release --lib` — all `pooled::par_fused`, `read::in_memory`, `placed::contiguous`, `settled_ranks`, `whole::b5`, `runs`, `rle`, `trace` tests **PASS** (note: `cargo test --release` timed out on unrelated exhaustive `bwt::tests::room_walk_crafted_permutations`).
- `cargo test --release --no-default-features --features out-scratch-flat,par-fused --lib -- pooled::par_fused read::in_mem` — **PASS (10/10)**.
- `cargo check --features kernel-hits && cargo check --features pooled-division` — **PASS**.
- `cargo clippy --all-targets -- -D warnings && cargo fmt --check` — **PASS** (after replacing one `if let Some(v)` with `.flatten()` in `finish_stripe` and formatting; semantically identical to the commit benchmarked in `compare.jsonl` and Cachegrind).
- `git diff origin/master -- src/ | grep -E '^\+.*unsafe'` — **zero new `unsafe`** (`#![forbid(unsafe_code)]` preserved in `src/pooled/par_fused.rs`).
- `bench/workstation-queue.txt` — **untouched**; no i9 run requested.
