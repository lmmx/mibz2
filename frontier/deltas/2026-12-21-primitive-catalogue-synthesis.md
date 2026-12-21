claim: none
by: antigravity
outcome: done
evidence: origin/evidence 4f2394a87fdcb2b25cbf4a8e051e7c925d22e6da; bench-primitive-catalogue-i9/20261221T025612Z-ea8c2507632f-batch-0000 (sha256 c7772c120512cad91c49dfd0baaabdf02cc0483afd5a3799988dbd671d4ced7b); PR #3841 (b0008e001), PR #3839 (0433206d0), PR #3846 (ea8c25076), PR #3848; docs/journal/2026-12-21-primitive-catalogue.md

# External primitive catalogue priced on i9 and bulk synthesis completed

**What was asked:** Survey outside implementations (`libsais`, `libbsc`, `libdeflate`, `zstd`, `simdjson`, `streamvbyte`, `FastPFor`, `sdsl-lite` papers only, `libcubwt` algorithms only, data-parallel literature, AVX2/BMI2 idioms), run brief BWT reference points, implement clean-room Rust + Lean specs, price on physical i9-10900K, link every primitive from its stage page, enforce traversal-order fusion codegen, and run bulk synthesis starting with high-CPU stages (Amendment 2).
**What I found:**
- Physical i9 run `bench-primitive-catalogue-i9/20261221T025612Z-ea8c2507632f` (02:56:12Z–02:57:53Z, `exit: 0`, `completeness: "final"`) delivered 94/94 samples (47 arms × `default` & `jcc32`) with 233/233 Open Wikidata exactness on every arm and tight `default`/`jcc32` parity.
- Key i9 paired ratios (vs scalar ref): `mtf_ssse3` 0.586× D / 0.578× J (`42.98` vs `73.39 ms`, confirming `hot-loop-chain-mtf-front V3/V3b`), `crc_pclmul` 0.036× (`16.03 GB/s`), `repeat_ssse3` 0.010× (`39.81 GB/s`), `rle1_avx2` 0.556×, `zr_avx2` 0.132×, `nib_avx2` 0.155×, `count0_avx2` 0.425×, `svb_ssse3` 0.055×, `cmp8_ssse3` 0.229×, `cmp32_avx2` 0.330×, `run_lanes_sse2` 0.380×, `pdep_bmi2`/`pext_bmi2` 0.011×; slower: `wildcopy_avx2` 1.051× vs ERMS, `chase_k8_gather` 2.113× vs `chase_k4`, `sel64_bmi2` 2.562× vs scalar.
- Phase 6 synthesis (unit-fixed against `251.98 ms x1` active 10T CPU, `alpha = 0.1641`, zero loopholes across 47 arms, 0 hand-fused, 116 legal arity-2 proposals): **no candidate clears the 3% full-decode gate**. Best: `ssse3_3shuffle_mtf_near32_v3b` `-0.928%` attenuated CPU (`-2.798 ms x1`, `microarch_only`, scalar-ceiling upper bound; shipped `runs::front_avx2_u8` already keeps `(f0, f1)` in registers); `repeat_ssse3` 10%-bytes `-0.219%`; `wildcopy_avx2` `+0.196%`; `chase_k8_gather` `+16.314%`; standalone settle `+49.143%`.
- Brief VM BWT reference points (233/233 Open exact): `mibz2_open` `682.774 ms` beats `libsais` v2.12.3 `freq` `744.444 ms`, `libbsc` v3.4.1 `nofreq` `790.877 ms`, and `libsais` `nofreq` `791.759 ms`.
**What changed:**
- Added `research/cost-map/results/primitive-catalogue.json` (47 arms, full provenance/licence, verified SHA-256) and `research/explorations/primitive-catalogue-synthesis/results/synthesis-results.json`.
- Fixed dict-shaped `paired_default` formatting in `research/cost-map/plan.py` and `docs/scripts/render_stages.py` (labeled `vs track base` with baseline arm); added catalogue tables across all 9 pages in `docs/site/stages/`.
- Fixed CPU-vs-wall unit bug and `trans256` per-element read/write scaling in `synth/run_synthesis.py`.
- Finalized Phase 4 & Phase 6 checkpoints in `docs/journal/2026-12-21-primitive-catalogue.md` and replaced the queued delta with this final delta.
**What's next:** Batch-dequeue `bench-primitive-catalogue-i9` from `bench/workstation-queue.txt` during the next queue reconciliation. The verified i9 priced catalogue is ready for future synthesis/cost-map reuse.
**Caveats:** `asm-check.json` covered 19 symbols (`mtf_front_shift_ssse3` was added after that snapshot). No external building block evaluated deleted algorithmic work on Open's pipeline (`microarch_only`). `Pass 1 -> induction` remained settled by PR #3838 (`5.39 ms x1`, `2.2%` ceiling).
**Incidents:** none
**Utility:** 3 | Delivers the complete physical-i9 priced external primitive catalogue (47 arms), Lean specs, clean-room kernels, stage-page integration, fusion codegen, and closed synthesis verdict.
