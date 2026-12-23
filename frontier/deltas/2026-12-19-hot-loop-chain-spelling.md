claim: hot-loop-chain-spelling
by: antigravity
outcome: done
evidence: docs/journal/2026-12-19-hot-loop-chain-spelling.md; research/explorations/hot-loop-chain-spelling/{README.md,spell-screen/src/main.rs,results/{timing_default.txt,timing_32b.txt,spill_audit.tsv,mca/*.txt}}; frontier/claims/hot-loop-chain-spelling-production.toml; frontier/dead-ends.tsv (4 kill rows)
verdict: keep

**What was asked:** apply the `elimination-chain` critical-path method (`objdump`, `llvm-mca -mcpu=skylake -bottleneck-analysis`, spill/STLF/reload audit, >= 4 variants, 15-round paired medians in default and 32B-aligned builds, byte-exactness on all 233 Open Wikidata blocks and `text_x4`) to Open's spelling hot loops (`Program::spell` and `out_tail_tour` + `evacuate_to_edges_u16`).
**What I found:**
- **Critical path and assembly audit (`233` Open Wikidata blocks, `26.57M` codes, `209.69 MB`, `81.29%` of bytes in `LONG` words averaging `99.8 B`; `text_x4` verified `0` Open blocks under `OpenCells::cap`):**
  - `Program::spell` (`P0`, `303` insns, `120 B` frame, `41` `rsp` refs, `14` calls) suffers `4.56M` misaligned 16B partial STLF stalls on `low[prev..prev+16]` (`73.45%` of `low` copies), `3.30M` redundant 16B `codes` stack stores, an unpredictable `1..8` `while mask != 0` trip count with a `6`-cycle `tzcnt`/`blsr` serial chain, and `1.71M` in-loop `memcpy@PLT` calls forcing pointer/mask reloads.
  - `out_tail_tour` (`T0`, `580` insns, `152 B` frame, `128` `rsp` refs, `20` calls) pays a `~75`-instruction `ChunkHit::Long` exit/re-entry tax `1.44M` times, carries a dead `len < 16` `memcpy@PLT` branch that forces outer-loop spills, and copies `81.29%` of output bytes via `16 B/cyc` SSE2 instead of `32 B/cyc` AVX2.
- **Keepers (all 15 arms 100% byte-exact on `233/233` blocks; 15 interleaved rotated rounds; frozen keep bar `<= 0.92` in both builds):**
  - **P6** (2x in-loop `LONG` + inline AVX2 32B/64B `LONG` copy): **`0.8139x` default (`-18.6%`) / `0.8570x` 32B-aligned (`-14.3%`)**, `15/15` rounds, `252` insns / `56 B` frame / `37` `rsp` refs / `8` cold calls.
  - **P7** (portable SSE2 fallback): **`0.8313x` default (`-16.9%`) / `0.8776x` 32B-aligned (`-12.2%`)**, `233` insns / `56 B` frame / `34` `rsp` refs.
  - **T5** (outlined single-`LONG` 2x + inline AVX2 32B/64B `LONG` copy in `out_tail_tour`): **`0.8550x` default (`-14.5%`) / `0.8831x` 32B-aligned (`-11.7%`)**, `15/15` rounds, `235` insns / `56 B` frame / `24` `rsp` refs / `2` cold calls.
- **Measured kills (recorded in `frontier/dead-ends.tsv`):** `P1`/`P2` (`u128` GPR `low`, `1.07–1.36x`), `P3`–`P5` & `T3`/`T4` (SSSE3/AVX2 `pshufb` inside `while mask != 0`, `0.952–0.986x` 32B), `T2` (4x unroll, `1.04–1.05x`), `T1`/`T6` (SSE2 in-loop 2x in `out_tail_tour`, `0.934–0.943x` 32B).
- **Whole-decode estimate:** on the 17% spelling share of i9 decode time, `T5`/`P6` project `~2.0–3.2%` whole-decode speedup under a single unified `~235`-instruction leaf function shared by both `out_tail_tour` and `Program::spell`.
**What changed:** added `docs/journal/2026-12-19-hot-loop-chain-spelling.md`, `research/explorations/hot-loop-chain-spelling/` (harness, 13 variants, raw `llvm-mca`, timing, and spill outputs), registered open production-port claim `frontier/claims/hot-loop-chain-spelling-production.toml` with the i9 confirmation protocol, appended 4 kill rows to `frontier/dead-ends.tsv`, and marked `frontier/claims/hot-loop-chain-spelling.toml` `status = "done"`. Zero edits to `src/`.
**What's next:** `hot-loop-chain-spelling-production` (open) ports the unified `P6`/`T5` leaf (with `P7`/`T6` portable fallback) into `src/open/out_tail_tour.rs` and `src/open/out_tail_tour/program.rs` under B5 review and runs the dual-build i9 confirmation test.
**Caveats:** VM-only timing on 4-vCPU Skylake-SP; physical i9 confirmation is deferred to `hot-loop-chain-spelling-production`.
**Incidents:** none
**Utility:** 3 | Identifies and quantifies the exact microarchitectural critical paths of both shipped spelling hot loops and demonstrates a unified 2x in-loop AVX2 kernel (`P6`/`T5`) that wins 11.7-18.6% across both builds with a 53-63% smaller stack frame.
