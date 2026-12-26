# Direct `decode_parallel` multicore scaling (`research/direct-multicore-scaling`)

- **Base:** `origin/master` `29ce1ebc8` (`v0.5.38` `d89d109f` + `#4027` `settled-front-ranks` + docs).
- **Scope:** multicore scaling of the exact direct contiguous decoder (`src/placed/contiguous.rs`, `src/placed/contiguous/budget.rs`, `src/open/out_tail_tour/program.rs`, `src/cache_hint.rs`). Does **not** duplicate A2 (`#4104`/`#4109`), narrow-ID/b2v9/LB64 (`#4105`/`#4106`), `#3923`, `#4100`, `#4101`, or `#4097`.
- **Archived i9 reconciliation (`research/composition-probes/direct-multicore-scaling/README.md`):**
  - `v0.5.38` fresh Wikidata x4 (`838,800,784 B`, 10W): `api_s = 125.77 ms` (`6.669 GB/s`), CPU `1,314.2 ms`, in-call CPU `>= 1,190.48 worker-ms` (`10T - C <= 6.69 ms`). Reaching `83.88 ms` (`10 GB/s`) requires removing `>= 351.7 worker-ms`.
  - Superlinear growth: 2.0 MiB/worker L3 cliff (`+963.5 MB/x4 DLmw` in `#4104`, `LLCmiss/KB` 2.13x and `IMC B/B` 2.26x from 4W→10W even in `lent`), `wiring` `1.808x` cycles (`BE 12.7% → 48.2%`), `induction` `1.159x`, `other_overhead` `1.658x`, cross-core `Buffer` bouncing (75.9% `Plan→Finish`, 59.2% `Finish→Plan`), two `std::thread::scope` waves (`2.36–2.77 ms` wall for `candidates()`), and SMT contention (`+162 ms` unpinned vs pinned in `recalibrate-0537-r3`).
  - Reconciled `contended-first-touch`: `insitu-8` (`189.72 ms`, `switches=2,736`) fell back to `StreamDecoder`, whereas `insitu-10` (`135.88 ms`, `switches=104`) ran `direct`.
- **Opt-in prototypes (all OFF by default; zero default-behavior change):**
  1. `direct-same-worker-sticky` (`S1a`, safe Rust): same-worker `Plan→Finish` fast path, sticky `local_buf`, `waiters`-guarded `notify_all()`.
  2. `direct-owner-affine` (`S1b`, implies `S1a`, safe Rust): owner-affine `Finish` (`soft_cap = 2*w`), heavy-block window `max(2*w, 16)`, hard `window = 6*w`.
  3. `direct-persistent-scope` (`S2`, safe Rust): merges `candidates()` + epoch 0 into one `std::thread::scope` wave using lazy `demand_zero::try_zeroed(cap_est)` with `epoch_with_flush` fallback on `need != 0`.
  4. `post-crc-clflushopt` (`F1`, x86_64 runtime-guarded `src/cache_hint.rs`): interior 64B-aligned `clflushopt` after tile CRC verification, gated on `capacity >= 32 MiB` and CPUID leaf 7 EBX[23] (`program.rs` retains `#![forbid(unsafe_code)]`).
  5. `direct-scaling-stats` + `#[doc(hidden)] pub mod direct_probe`.
- **Key local evidence (exact parity verified; no VM wall claims):**
  - `sim_window.py`: naive `window=20` regresses `wikidata_x4` (`99.70 → 105.50 ms`, idle `0.50% → 5.97%`); heavy-block-aware admission keeps `wikidata_x4` at `99.70 ms` and speeds `slow_head` `55.12 → 46.98 ms`.
  - Fixed counters (`w=10`): `S1a` hits `15.8%` fast path on `wiki48` (`28.1%` on `text_x8`), skips `71–90%` of `notify_all()` calls, keeps `pkP`/`pkCapMB` flat/lower, and with `S2` cuts `locks` `490 → 446 (-9.0%)` (`264 → 214, -18.9%` on `text_x8`) and `scopes` `2 → 1`. `S1b` slashes `f2p_diff` (`45.2% → 11.8%` on `wiki48`, `48.0% → 9.8%` on `text_x8`) **but** doubles `text_x8` live buffers (`14 → 23`, `9.22 → 20.31 MB`).
  - `cg4_*` (Valgrind 3.22, single-worker end-to-end incl. corpus gen; Valgrind simulated 48 MB LL per stderr warning): `S1a` `+0.0004% Ir`, `S1b+S2+F1` `+0.0088% Ir`.
  - Disassembly confirms tight 4-instruction `clflushopt BYTE PTR [reg]` loops strictly after `crc::update_with` on interior 64B-aligned lines.
  - Tests: `cargo check --features direct-owner-affine,direct-persistent-scope,post-crc-clflushopt` (0 warnings); default `placed::contiguous` 27/27 ok; `direct-persistent-scope` `budget::tests` 7/7 ok; all 6 probe arms byte-exact with dense-magic/corruption refusal parity.
- **Note on remaining counter omission:** `src/placed/contiguous.rs:818` omits `mutex_locks += 1` in non-`S2` sticky `Work::Finish` return (`S1a`/`S1b` `locks` undercounted; `S1a+S2` / `S1b+S2+F1` exact).
- **Next steps (physical i9-10900K qualification, no dispatch run here):**
  - Benchmark `base`, `s1a`, `s2`, `f1`, `s1a_s2`, `s1a_s2_f1` (and optional `s1b` diagnostic) on 10W Wikidata x4 (`n=12`) + `text` (`7.9 MB < 32 MiB` no-op guard for `F1`), collecting `api_s`, `cpu`, `rss_kb`, `context-switches`, `minor-faults`, `uncore_imc` R/W, `LLC-load-misses`, `cycle_activity.stalls_l3_miss`, `offcore_requests_outstanding`, and `jcc32`.
  - Re-evaluate composition on top of `#4104`/`#4109` (A2) once measured, and test deferring sticky `old` buffer return to the next `take()` lock to save ~95 additional mutex locks.
