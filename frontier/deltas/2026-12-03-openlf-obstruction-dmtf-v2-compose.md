claim: decoder-composition--openlf-obstruction-dmtf-v2-compose
by: antigravity
outcome: done
evidence: research/composition-probes/openlf-obstruction-dmtf-v2-compose/{PROTOCOL.md,REPORT.md,findings.tsv,data/MANIFEST.sha256}; protocol 02c8e5b2; #2422 1d0747fb

**Wall outcome:** physical i9-10900K wall performance of the repaired M2 kernel remains unmeasured here (§2c/#2397); all timings below are 2-vCPU Haswell Xeon VM thread/process CPU screening + Valgrind Callgrind (elapsed VM wall reported separately in `REPORT.md`, 2–3× hypervisor steal). No production `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json` edits; zero new `unsafe` (`#![forbid(unsafe_code)]` across 100% of library modules).

**Root causes established on real pinned Wikidata (431 blocks, 209.70 MB, 12 streams):**
- `#2392` Reverse `OpenLF` (`V4`) regressed at 1T/4T because 7.4% of thin runs (1.04M runs, 35.9% of `m` rows) have `w=5..16` hitting `#[cold] wire_tail_5_to_16`, 5.49% (771,658 calls, 3,355/block) hit `#[cold] wire_cross_rv`, and `Orig` spelling incurs 1.68M cold slab calls (`tape_long=6.5%`, `dual_fast=89.1%`), adding `+198k Bcm` and `+38.0M Ir` on `w00` vs `#2391` `C2_v2_dual2inl`.
- `#2392` Direct AVX2 MTF into Forward `OutQ16` `Slot4` (`C3_orig_dmtf` and `M1_clean_dmtf_fwd`) is a structural obstruction: `flush_chunk_slot4_avx2` executes `63.9M Ir` (`+11.5M Ir` vs unfused `V2MaximalSink + Slot8` `52.4M Ir`) and doubles `L3_2M DLmr` (`100.1k` vs `51.3k`) under YMM+OutQ register pressure; `M1_clean_dmtf_fwd` regressed Wikidata `1.045–1.062x` vs `C3` (`1.126–1.152x` vs `C2_v2_dual2inl`) and still regressed `runs` (`1.067–1.101x`). Keep Forward `CO-L1RC` unfused (`C2_v2_dual2inl` = 1T champion, `-23.2%` vs `C0_ship`).

**Concrete result (`M2_lf_w8inl_dual2inl`):**
- Composing guard-clean `V2MaximalSink` `ColumnDirect` delegation + inline branchless SIMD `wire_lf_w8_inl` + branchless `wire_cross_rv_simd` + `#2391` V2 single-load `chase_batch` + reverse `rchunks_exact(2)` `Dual2Inl` spelling (zero `OutQ16`, zero `bwt_out`) cuts `V4_orig_openlf` by `-23.31M Ir` (`-6.7%`) and `-123.0k Bcm` (`1,311.3k`, beating `C2_v2_dual2inl`) while keeping `-17.5% L2_256K DLmw` (`1,133.5k` vs `1,374.6k`).
- **Rule 0:** `cargo clippy --release --all-targets -- -D warnings` clean, 2/2 release unit tests pass (`13/13` malformed `ErrorKind` parity seq+par), `168/168` exact SHA-256 parity on both `default` and `JCC-32B`.
- **Rule 2 (1T Wikidata `COLD64M`, `n=7`):** beats `V4_orig_openlf` 7/7 on both builds (`0.9249 [0.888,0.948]` def; `0.9513 [0.947,0.965]` JCC-32B), erases `V4`'s deficit vs `C3_orig_dmtf` (`1.009x`/`0.998x`), and leaves a JCC-invariant `+7.0–7.5%` 1T gap vs `C2_v2_dual2inl` (scoped 1T obstruction from `DirectOpenLfSink` + `wire_lf` `+14.67M Ir`).
- **Rule 3 (6-Guard Panel & 2T Wikidata):** 12/12 GUARD CLEAN across `text`, `records`, `random`, `runs`, `pattern`, `onebyte` on both builds (curing all four `#2392` regressions while beating `C2_v2_inllong` by `-1.8%` to `-8.5%` on `text`/`pattern`/`runs`/`onebyte`). At 2T Wikidata (persistent worker pool + cross-stream level-tagged cache), `M2_lf_w8inl_dual2inl` beats `V4_orig_openlf` 7/7 (`0.920x` def / `0.971x` JCC), flips to beat `C3_orig_dmtf` (`0.933x` def / `0.953x` JCC), and narrows its gap to `C2_v2_dual2inl` from `+7.5% -> +1.55%` (`1.0155 [0.974,1.019]` def) and `+7.0% -> +5.4%` (`1.0540 [0.993,1.092]` JCC).

**Next:** Queue a bounded §2c/#2397 physical i9-10900K transfer screen comparing `C0_ship`, `C2_v2_dual2inl`, `V4_orig_openlf`, and `M2_lf_w8inl_dual2inl` on elapsed wall at `1/4/8/10/12T` on real Wikidata ×4 + 6 guards (spec in `REPORT.md`) once existing workstation queue holds clear.

**Utility:** 3 | root-causes both #2422 Wikidata regressions, closes Direct-MTF-into-Forward-Slot4 as a clean obstruction, rescues Reverse OpenLF by 5–8% with 12/12 guard cleanliness and strong 2T concurrency convergence, and preserves an actionable physical i9 10–12T crossover test.
**Incidents:** none.
