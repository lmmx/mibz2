claim: none
by: antigravity
outcome: partial
evidence: PR #3841 (b0008e0011f6c26953f3b449b0a1c1a34ed9f294), PR #3839 (0433206d058fda135d22db0497c87ee52273f94e), PR #3846 (ea8c2507632f04596a8d4730fce7c827ccb862a0), ready/bench-primitive-catalogue-i9@ea8c2507632f04596a8d4730fce7c827ccb862a0, docs/journal/2026-12-21-primitive-catalogue.md

# External primitive catalogue built, verified, integrated, and queued for i9 pricing

**What was asked:** Build a priced external primitive catalogue (`libsais`, `libbsc`, `libdeflate`, `zstd`, `simdjson`, `streamvbyte`, `FastPFor`, `sdsl-lite` papers only, `libcubwt` algorithms only, data-parallel literature, AVX2/BMI2 idioms), run brief BWT reference points, implement clean-room Rust + Lean specs, price on physical i9-10900K, link from stage pages, enforce traversal-order fusion codegen, and run bulk synthesis starting with high-CPU stages (Amendment 2).
**What I found:**
- Brief VM BWT reference points (233/233 Open Wikidata blocks exact, 1 core): `mibz2_open` 682.774 ms (3.256 ns/B) beats `libsais` v2.12.3 `freq` 744.444 ms, `libbsc` v3.4.1 `nofreq` 790.877 ms, and `libsais` `nofreq` 791.759 ms; `libbsc` delegates directly to bundled `libsais` 2.12.2.
- 43 atomic DSL primitives (0 hand-fused), 116 legal arity-2 traversal-order fusion proposals, `LeanBwt/Primitives/Catalogue.lean` compiled green under Lean 4.37.1 (`lean-docs` CI on PR #3839), zero-dep `catalogue-kernels/` passing 26/26 exhaustive tests and 233/233 Open exactness, `B5_REVIEW.md` HIGH/MEDIUM resolved, `asm-check.json` `all_ok: true` across 19 SIMD/BMI/PCLMUL symbols on both `default` and `jcc32`.
- VM dry-run only (NOT i9 prices): `mtf_ssse3` (dead-end row 140) 0.569× (`84.86` vs `149.26 ms`); `chase_k8_gather` 1.81× slower than `chase_k4` (`6.84` vs `3.78 ms`, confirming rows 44/126); `crc_pclmul` 0.047×, `rle1_avx2` 0.402×, `repeat_ssse3` 0.012×, `wildcopy_avx2` 0.936×, `svb_ssse3` 0.072×.
- `bench-primitive-catalogue-i9` is queued and signalled (`ready/bench-primitive-catalogue-i9` verified on `origin` at `ea8c2507632f04596a8d4730fce7c827ccb862a0`), but `origin/evidence` had zero receipts through 03:00Z (last commit `fe0c1cc58` at 23:18Z; `ready/bench-atlas-stack-i9` at `61f817308` is also waiting).
**What changed:**
- Merged PR #3841 (`b0008e001`): `kind: "generic"` multi-track runner in `bench/coop_kernel_bench.py`.
- Merged PR #3839 (`0433206d0`): Phases 1–3, 5, `catalogue-kernels/`, `bwt-ref-points/`, `Catalogue.lean`, `synth/`, `parse_i9_bundle.py`, `asm_check.py`.
- Merged PR #3846 (`ea8c25076`): `bench/cooperative/bench-primitive-catalogue-i9.json` + queue row.
- This PR: added `load_primitive_catalogue()` + `catalogue` CLI to `research/cost-map/plan.py` (with unit test), added `render_stage_catalogue_table` / `render_overview_catalogue_table` to `docs/scripts/render_stages.py` (with unit test; no placeholder markers added to `docs/site/stages/` until physical i9 JSON exists), updated journal Phase 4 checkpoint.
**What's next:** Once `origin/evidence` receives `receipts/bench-primitive-catalogue-i9/*/evidence.json` (`completeness == "final"`):
1. `git fetch origin evidence && python3 research/explorations/primitive-catalogue-synthesis/parse_i9_bundle.py`
2. Add `<!-- stages:begin {slug}-catalogue-table -->` in the 8 stage pages + `overview-catalogue-table` in `index.md`, then run `python3 docs/scripts/render_stages.py --write && --check`.
3. Run `python3 research/explorations/primitive-catalogue-synthesis/synth/run_synthesis.py` (check `gen_fuse_*` pricing and 3% full-decode gate against actual parent; append Phase 4 final + Phase 6 checkpoints to journal).
**Caveats:** Zero physical i9 prices exist yet for `bench-primitive-catalogue-i9`; VM dry-run figures are directional only. `asm-check.json` verified 19 symbols (`mtf_front_shift_ssse3` was added separately after that snapshot). No `primitive-catalogue.json` or stage-page tables were committed prematurely.
**Incidents:** none
**Utility:** 2 | Catalogue, Lean specs, clean-room kernels, fusion codegen, planner/docs integration, and verified i9 signal are landed; physical i9 receipt readback and synthesis remain.
