# Investigation Log: `decoder-composition-capability`

- **Claim:** `frontier/claims/decoder-composition-capability.toml`
- **Hold session:** `8301089114c2`
- **Pinned baseline commit (`origin/master`):** `916e47c5` (`mibz2 0.5.23`, default features, zero root edits)
- **Toolchain:** `rustc 1.99.1 (58cf8f9c3 2026-10-13)`
- **Hardware (local diagnostic only, NOT target i9-10900K):** 2-vCPU `Intel(R) Xeon(R) CPU @ 2.30GHz` (x86_64 with AVX2, BMI1, BMI2, POPCNT, LZCNT, PCLMULQDQ; Haswell/Broadwell class)
- **Effort budget:** Maximum 6 active work hours cumulatively across holders/compactions (claim `stop_test`); this session budget: 2.0 active hours. Consumed so far: 0.25 h (source/dead-ends audit + corpus materialisation).

---

## Frozen Pre-Data Contract (written before any timing measurements)

### 1. Research Question & Mechanism

In current production `mibz2` (`v0.5.23+`, `916e47c5`), decoding a compressed bzip2 block crosses three materialised intermediates and one serial station bottleneck:

1. **Serial scanner `S` (`src/block.rs` + `src/huff.rs`):** `Huff::decode_run` already stages decoded Huffman symbols in a `1 KiB` L1d-hot `chunk: [u8; 1042]` (+ sparse `Patches` for symbol `256`), then `Patches::flush` widens `u8 -> u16` into `syms: Vec<u16>` (up to `1.8 MiB/block`, `~260 KiB/block` on Wikidata) and sends `Vec<u16>` across a channel to a worker.
2. **Worker `M` (`src/runs.rs` / `src/mtf.rs`):** Reads `syms: Vec<u16>` twice (`build_bitmaps` + MTF/RLE2) from L2/L3 and writes `runs: Vec<u16>` (`~130-200 KiB/block` on Wikidata) or `ll: Vec<u8>` (`900 KiB/block` on random/records).
3. **Worker `A6a` (`src/open.rs`):** Reads `runs: Vec<u16>`, re-merges cap-127 splits into maximal runs, and populates `OutQ16` + `strips`.

**Architectural challenger:** Replace `Patches::flush` -> `Vec<u16>` with a direct L1d-chunked cross-stage pipeline (`ChunkSink`) feeding **Chunked pure-`u8` AVX2/XMM MTF+RLE2** directly into:
- **`OpenFold` (`OutQ16` + `strips`)** on Open-eligible blocks (`wikidata`) — **eliminating both `syms: Vec<u16>` and `runs: Vec<u16>` completely**, with streaming Open admission guards (`records_so_far`, `f.m`, `ns`) and sound fallback;
- **Direct `Segmented` sinks (`ll: Vec<u8>` or compact `runs` without `syms`)** on non-Open blocks (`text`, `random`, `records`, `runs`, `pattern`, `onebyte`) — **eliminating `syms: Vec<u16>` (up to `1.8 MiB/block`) on every corpus**;
- **Parallel 48-bit magic-finder block dispatch (`Finder` + worker-owned fused block decode + exact sequential chain verification)** — eliminating the serial scanner station (`S`) and cross-thread `syms` handover simultaneously, so every worker decodes `Huff -> ChunkMtf -> OpenFold/Segmented -> lanes/Segmented -> RLE1+CRC` locally in private cache.

### 2. Controls, Inputs & Exactness Contract

- **Pinned production controls:**
  - `prod_open_1t`: `mibz2::decode_with::<mibz2::bwt::OpenCells>(data, Kernels::detect())` (production Open-route worker kernel, 1T).
  - `prod_default_1t`: `mibz2::decode(data)` (production 1T default).
  - `prod_par_2t`: `mibz2::decode_parallel(data, 2)` (production 2T parallel decoder).
  - `unfused_local_1t`: identical copied production kernels (`huff -> Vec<u16> -> runs::front -> OpenCells/Segmented -> RLE1+CRC`) inside the same binary, isolating factorisation gain from cross-crate/codegen layout drift.
- **Representative corpora (pinned):**
  - Primary: `wikidata.bz2` (`bench/wikidata.json`, 11,854,933 B compressed -> 209,700,196 B decoded, 431 real Wikimedia blocks, 233 Open blocks) and `text.bz2` (scale 1: 7.94 MB; scale 4: 31.75 MB, pinned v0.5.22 tree via `ab gen`).
  - Secondary guards: `random.bz2`, `records.bz2`, `runs.bz2`, `pattern.bz2`, `onebyte.bz2` (scale 1 and scale 4 via `ab gen`).
- **Deterministic adversarial & malformed-input suite:**
  - Empty stream, bad stream magic, bad block level (`0`, `'a'`), truncated stream header / block header / selectors / code lengths / bitstream, bad block magic, randomised block flag, bad `orig_ptr` (`> 10 + max_len` and `>= n`), `n_in_use == 0`, `n_in_use == 256` (`alpha == 258` with dense symbol-`256` patches across chunk boundaries), bad group count (`1`, `7`), bad selector (`>= n_groups`), selector overrun, bad Huffman code, RLE2 overflow (`> max_len` and `span > 22`), block CRC mismatch, combined stream CRC mismatch, trailing garbage, multi-stream concatenated `.bz2`, false 48-bit `BLOCK_MAGIC`/`END_MAGIC` embedded in payload, valid block spliced inside payload, runt blocks, run-only blocks, RLE2 runs spanning 1 KiB chunk boundaries, and non-injective `seq_to_unseq` synthetic blocks.
- **Exactness requirement (hard gate):**
  - Byte-identical decoded output (SHA-256 + full byte comparison) against `mibz2::decode` on every valid corpus and adversarial stream.
  - Identical `ErrorKind` on every malformed stream.
  - Real output consumer charged: every timed decode produces full RLE1-expanded, CRC-verified output bytes and computes an explicit checksum/length check; zero omitted stages.

### 3. Measurement Controls & Full Paid Cost Accounting

- **Charged costs:** discovery (`Finder` in parallel mode), Huffman header/selector/table build/decode, chunked MTF+RLE2, streaming admission & any bailout/replay cost, Open (`OutQ16` + `endpoint` + `wire` + `lanes::walk`) or Segmented (`build_lf` + `walk_segments_room`), RLE1 + CRC32, sequential chain verification, output assembly, tracked peak scratch bytes, and process `VmHWM` peak RSS.
- **Build controls:** BOTH default release (`rustc 1.99.1`, `opt-level=3`, `lto="fat"`, `codegen-units=1`) AND JCC-32B aligned (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`).
- **Cache controls:** BOTH warm AND L3-cold (64 MiB eviction sweep before each timed decode).
- **Pairing:** Interleaved alternating rounds (`n >= 7` exploratory, `n >= 11` confirmation); `CLOCK_THREAD_CPUTIME_ID` (1T pinned CPU 0) and monotonic wall time (1T and 2T); report median, geometric mean ratio, 95% t-CI on paired log-ratios, and `[min..max]` overlap.

### 4. Frozen Decision Rules (Pass / Rescue / Stop)

1. **Exactness gate (hard):** 100% pass across all 7 corpora and full adversarial/malformed suite before any timing counts.
2. **Single-thread work-elimination gate (`V1`–`V3` vs `unfused_local_1t` and `prod_open_1t`, JCC-32B aligned, 1T pinned CPU 0):**
   - **PASS:** Primary `wikidata` total 1T CPU ratio `<= 0.94` (95% CI upper `< 0.96`), primary `text` ratio `<= 1.01`, all secondary guards (`random`, `records`, `runs`, `pattern`, `onebyte`) `<= 1.03`, and per-worker intermediate scratch reduced by `>= 1.5 MiB` (`syms` + `runs` eliminated).
   - **PARTIAL / RESCUE:** Primary `wikidata` improves (`< 0.97`) while a guard or `text` regresses (`> 1.03`), or chunk-size/admission overhead erodes part of the gain -> diagnose exact stage cost and run a distinct rescue variant.
   - **STOP (scoped obstruction):** Total 1T CPU fails to beat `unfused_local_1t` (`>= 0.98` JCC-32B) across distinct chunk-size / route-selection / composition variants.
3. **Multi-thread parallel composition gate (`V4` parallel magic-finder + fused workers vs `prod_par_2t` at 2T on this 2-vCPU VM):**
   - **PASS:** 100% exact on all 7 corpora + false-magic/corrupt adversarial suite; 2T wall `<= 0.92` on `wikidata`, `<= 0.95` on `text`, `<= 0.95` on `random`/`records`, and process `VmHWM` `<= 1.00x` `prod_par_2t`.

---

## Planned Variant Sequence (appended before timing each variant)

- **V1 (`fused_open_fold_and_seg_ll`):** `1 KiB` L1d chunked `Huff -> u8 AVX2/XMM ChunkMtf -> Open FoldSink` (zero `syms`, zero `runs`) with streaming Open admission guards and bailout replay to zero-`syms` `Huff -> ChunkMtf -> Segmented` (`ll` or `Runs`).
- **V2 (rescue/refinement, informed by V1):** Header (`n_sel`) + chunk-0 route prediction to eliminate bailout replay on `text`/`random`/`records`, chunk-size sweep (`1K / 2K / 4K`), and `Segmented` direct-`ll` vs `RunsSink` comparison on `text`.
- **V3 (composition, if V1/V2 pass):** Compose zero-`syms` `Huff -> ChunkMtf -> FoldSink` with compact `A6b` `overlay_aos` + L1d per-char dict (charging full build+walk+RLE1+CRC) to measure joint cross-stage worker+scanner reduction.
- **V4 (parallel end-to-end composition):** AVX2 48-bit magic `Finder` + per-worker fused `Huff -> ChunkMtf -> OpenFold/Segmented -> RLE1+CRC` + exact sequential chain verification vs `mibz2::decode_parallel(data, 2)`.

*(Raw measurements and variant verdicts will be appended below without altering any frozen rule above.)*
