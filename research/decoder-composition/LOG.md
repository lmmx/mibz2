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

---

## Takeover checkpoint — session `c2ed63a9c83a` (claude), 2026-12-02T02:55Z

- Prior hold `8301089114c2` (antigravity) ran 01:37–02:43Z (about **1.1 active hours**, not the 0.25 h written above; charged as 1.1 h). Its code was preserved at `origin/preserve/decoder-composition-capability-20261202T013006Z-d08b1b-p1` (`5307843720`) with **no timings**; frozen contract above is untouched and binding.
- New hold base: `origin/master` `bf473dd0` (v0.5.23 + process-only commits since `916e47c5`; production `src/` relevant to these arms unchanged — verified below by the `prod_*` control arms being linked from this tree, not a copy).
- Hardware for this session (local diagnostic only, NOT the i9): 4 vCPU `Intel Xeon Processor @ 2.10GHz` (AVX2, BMI2), `rustc 1.99.1`.
- Budget: 6.0 h total; 1.1 h charged to prior holder; this session caps itself at **3.5 h** (to 08:30Z at the latest), leaving ≥1.4 h for a successor.

### Exactness gate (frozen rule 1) — result before any timing

`decoder-composition check corpora/gen` (wikidata 431 blocks + `ab gen … 1` text/random/records/runs/pattern/onebyte, + 30 adversarial/corrupt streams) × 12 arms: **ALL EXACT, 444/444** (byte FNV + length vs `mibz2::decode`; identical `ErrorKind` on corrupt cases). Rule 1 PASS.

### Census (no timing)

| corpus | blocks | Open | runt | V1 bail | unfused scratch KiB | fused scratch KiB |
|---|---:|---:|---:|---:|---:|---:|
| wikidata | 431 | 233 | 198 | 0 | 5974.9 | 2159.5 |
| text | 8 | 0 | 0 | 7 (V2 header route: 0) | 3266.3 | 9010.9 |
| random | 3 | 0 | 0 | 1 | 2761.0 | 2960.9 |
| records | 3 | 0 | 0 | 1 (V2: 0) | 2761.0 | 6032.9 (V2 5099.0) |
| runs | 1 | 0 | 0 | 0 | 1966.9 | 1126.0 |
| pattern | 6 | 0 | 6 | 0 | 2774.8 | 7064.0 |
| onebyte | 1 | 0 | 1 | 0 | 1979.3 | 124.1 |

Wikidata tracked worker scratch falls by 3815 KiB (the frozen `>= 1.5 MiB` scratch clause holds there); **text, records and pattern scratch rise 1.8–2.8x** on the non-Open route — a memory-guard risk to be charged, not ignored.

### First timings (exploratory, n = 11, this VM, default build) — raw files in `results/`

`results/2026-12-02-default-warm-1t.txt`, `results/2026-12-02-default-warm-2t.txt`. 1T pinned CPU 0, warm. Run-to-run spread on this shared VM is about ±15% (min..max), so 1T CIs are wide.

- **1T (frozen rule 2, vs `unfused_local_1t`, CPU):** wikidata `v1_fused_1k` 0.981 [0.934, 1.032], `v2_fused_1k_early` 0.995 [0.915, 1.083], `v2_fused_2k_early` 0.923 [0.860, 0.991]; text `v1_fused_1k` **1.244 [1.189, 1.302]**, `v2_fused_1k_early` 1.046 [0.998, 1.097], `v2_fused_2k_early` 1.058 [1.011, 1.108]. Default build only; JCC column not yet run. Not a PASS under rule 2 (needs wikidata <= 0.94 with CI upper < 0.96 and text <= 1.01); no verdict yet (JCC arm missing, n small).
- **2T (rule 3, vs `prod_par_2t`, wall):** wikidata `unfused_par_2t` **0.779 [0.755, 0.804]**, `v4_par_2t_1k` 0.739 [0.689, 0.794], `v4_par_2t_2k_early` 0.755 [0.674, 0.845]; text/random/records small-corpus walls 0.92–1.37 (20 ms decodes; finder + thread start dominate).
- **Reading:** almost all the 2T wikidata gain is already in `unfused_par_2t` (same pool, *unfused* kernels), so it is the **division of work** (pool + finder), not the fusion. But `prod_par_2t` is a confounded control: production at `threads = 2` runs 2 eager `Cells` workers **plus** a serial scanner thread (more cores, different kernel), while the pool runs 2 threads with `OpenCells`. Rule 3 as frozen compares against it; the result stands as recorded, but it cannot attribute cause.

### V5 (appended before timing): equal-core-budget division, matched kernel

- **Mechanism:** with workers now cheap enough that the serial scanner is no longer far below `W/k` (DECODER.md: v0.5.23 `S = 140 ms`, `W/8 = 146.9 ms` on the i9), giving the scanner's core to a whole-block worker and letting every worker scan its own blocks (AVX2 magic finder + exact serial chain verification) changes the bound from `max(S, W/w)` to about `(W + S)/(w + 1)` + finder + chain. Pooled-scan #942 was KILLed comparing **equal worker counts** (the control kept an extra scanner core) on 26 Nov construction costs; this is the equal-*core* comparison it did not make.
- **Arms:** control `prod_open_w{w}` = production `StreamDecoder::workers_with::<OpenCells>(w, SLOTS_PER_THREAD*w, k)` driven exactly as `mibz2::decode_parallel` (scanner thread + feeder + reader) — production code, linked, not copied; challengers `unfused_pool_t{w+1}` (same pool, unfused kernels) and `fused_pool_t{w+1}` (pool + V2 2K early fused kernels). Budgets on this 4-vCPU VM: w = 1, 2, 3 vs t = 2, 3, 4.
- **Smallest falsifier:** at equal core budget the pool's wikidata wall is not below the control (ratio CI upper >= 1.00) at w = 2 and 3. Exploratory only (local VM, not the i9); records `VmHWM` per arm in separate processes.

### V5 and frozen-rule results (exploratory, this VM; raw files in `results/`)

Commands: `decoder-composition bench corpora/gen4 --rounds 15 --unpinned --arms …` (scale-4 `ab gen` guards + wikidata), `rss` ×3 separate processes, `finder`, `examples/station_balance` pinned. Every timed decode asserts byte length + FNV against `mibz2::decode`. The bench now also prints whole-process CPU per decode (`CLOCK_PROCESS_CPUTIME_ID`, all threads) and `busy = cpu/wall`.

**This VM's stations** (`station_balance`, pinned, best-of-7 per block): wikidata `S = 39.18 ms`, `W = 277.49 ms`, `k* = 7.08` (i9 v0.5.23 about 8.4 from DECODER.md); text 5.15, random 3.98, records 3.45.

**V5, equal core budget, matched OpenCells kernel** (`results/2026-12-02-v5-equal-cores-gen4.txt`; wall ratio vs `prod_open_w{w}`, then whole-process CPU ratio):

| cores | corpus | unfused pool wall | fused pool wall | unfused pool CPU | fused pool CPU |
|---|---|---:|---:|---:|---:|
| 3 (w=2 vs t=3) | wikidata | 0.718 [0.671, 0.769] | 0.664 [0.627, 0.703] | 0.933 [0.883, 0.985] | 0.874 [0.835, 0.916] |
| 3 | text | 0.711 [0.670, 0.754] | 0.794 [0.756, 0.834] | 0.930 | 1.001 |
| 3 | random | 0.827 [0.763, 0.896] | 0.798 [0.748, 0.852] | 1.010 | 0.984 |
| 3 | records | 0.935 [0.881, 0.992] | 0.883 [0.834, 0.935] | 1.077 [1.028, 1.127] | 1.025 |
| 4 (w=3 vs t=4) | wikidata | 0.874 [0.829, 0.922] | 0.855 [0.818, 0.894] | 0.937 [0.908, 0.966] | 0.916 [0.885, 0.947] |
| 4 | text | 0.804 [0.750, 0.861] | 0.834 [0.788, 0.883] | 0.929 | 0.951 |
| 4 | random | 0.880 [0.831, 0.932] | 0.895 [0.865, 0.925] | 0.964 | 0.970 |
| 4 | records | 0.937 [0.879, 0.998] | 0.952 [0.888, 1.020] | 0.998 | 1.015 |

Against production's **own** plan for 4 threads (`mibz2::decode_parallel(data, 4)`; `results/2026-12-02-v5-own-plan-4.txt`): wikidata unfused pool 0.756 [0.725, 0.787], fused 0.711 [0.674, 0.749]; text 0.875 / 0.908; random 0.973 / 0.984; records 0.893 / 0.946. (Incidental: on this generic 4-core VM, production's own plan at 3–4 threads uses eager `Cells` and is 1.20x the wall of 3 `OpenCells` workers on wikidata; not pursued here.)

**Peak RSS** (`VmHWM`, median of 3 separate processes, KiB; `results/2026-12-02-rss.txt`): wikidata `prod_open_w3` 241,992 vs `fused_pool_t4` 238,304 (0.985x), `unfused_pool_t4` 240,748 (0.995x); records 61,932 vs 51,944 (0.84x) / 58,140 (0.94x); **text 51,744 vs 56,824 (1.098x) / 57,536 (1.112x)**. Text's pool memory rises because each pool worker owns a whole-block scratch plus up to `8 × workers` finished blocks in the reorder map, where production's text path holds less in flight.

**Serial finder** (`results/2026-12-02-finder.txt`): wikidata 11.85 MB in 1.48 ms (8.0 GB/s), 431 candidates = 431 blocks (no false positives); text/random/records 0.31/0.81/1.40 ms. At the i9's x4 input this is about 4.8 ms (#942's K4 measured 4.82 ms), about 3.4% of an 84–140 ms wall if left serial.

**Frozen rule 2 (1T fused vs `unfused_local_1t`, CPU, pinned CPU 1, n = 11; `results/2026-12-02-rule2-1t-default-and-jcc.txt`):** JCC-32B wikidata `v1_fused_1k` 0.953 [0.897, 1.013], `v2_fused_2k_early` 0.959 [0.924, 0.995], `v2_fused_1k_early` 1.000; text `v1_fused_1k` 1.273, `v2_fused_1k_early` 1.095, `v2_fused_2k_early` 1.083 [1.035, 1.134]. Default build: wikidata 0.974–1.000, text 1.045–1.251. **Verdict by the frozen rule: PARTIAL / RESCUE** (wikidata below 0.97 in JCC while text regresses above 1.03; not PASS, not STOP). Scratch clause holds on wikidata (−3.8 MiB tracked) and fails on text/records/pattern (1.8–2.8x).

**Frozen rule 3 (V4 2T vs `prod_par_2t`, wall):** wikidata 0.739–0.755 PASS its 0.92 bar, but at scale 4 text 1.056 [0.965, 1.155] (`2k_early`), random 1.15–1.16, records 1.24–1.26 (`results/2026-12-02-rule3-2t-gen4.txt`; scale 1 likewise). **Verdict by the frozen rule: FAIL (guards).** Cause, from V5: `prod_par_2t` spends 2 workers *plus* a scanner core; at equal cores the same pool wins on every guard.

### Reading (exploratory; what is and is not established)

1. **The removed cost is the serial station, not the fused intermediate.** At equal cores the unfused pool already takes 0.72–0.87x wikidata wall; fusing `syms`/`runs` away adds 0–6% wall at 3–4 cores and costs text 1T CPU (+4..+27%) and text RSS (+10%). The matched unfused pool also does **less total CPU** on wikidata (0.93–0.94x): the cross-thread `syms` handover, scanner→worker queueing and production's pipeline machinery cost more than the per-worker Huffman table builds the pool repeats.
2. **The work bound says the pool's equal-core advantage is smallest at the knee:** pool `≈ (W+S)/(w+1)` against production `max(S, W/w)`; they tie at `w = k*`. On the i9 at the shipped 10T pinned plan (8 workers + scanner; 174.9 ms measured against a 146.9 ms `W/8` bound) the gain must come from (a) the measured total-work reduction (0.92–0.94x here) and (b) less coupling (production's measured wall exceeds its bound by 19%; here `busy` rose from 3.26–3.44 to 3.43–3.57 of 4). **Derived, not measured:** `(1175 + 140 ms) × 0.93 / (10 × 0.87) ≈ 141 ms` at 10 pool threads on the i9 (about 6.0 GB/s against 4.80 measured). This multiplies a VM CPU ratio into i9 stations: VM-to-i9 transfer for scanner work is about 1:1 and for compute worker levers 0.2–0.5x (vm-i9-transfer-ledger), so treat it as a reason for target-machine evidence, not a projection of record.
3. **What #942 already settled stays settled:** at equal *worker* counts (control keeps an extra scanner core) pooling moves the scan onto workers and loses below the knee. V5 asks a different question (equal *cores*, current workers) and its wins do not reverse that verdict.
4. **Risks the production path must carry:** whole-input availability (this pool needs the full compressed slice; the streaming `StreamDecoder::write` path needs seam handling as in `pooled-scan-hybrid`'s design notes), adversarial false-magic amplification (each false candidate is decoded until it fails; the chain verifier keeps output exact, but CPU is wasted), text RSS (+10%), and the AVX2 finder's `unsafe` (B5).

### Budget and next action

- Consumed: prior holder 1.1 h + this session about 0.5 h (02:50–03:20Z by the container clock, including V6) = **1.6 h of 6.0**. No workstation, spend, launch or root changes.
- **Smallest next eligible action (outside this hold):** target-machine evidence for the equal-core pool on the i9 — 10 pool threads (unfused production kernels, finder overlapped or serial) against the shipped v0.5.23 10T plan on wikidata x4 and the text/random/records guards, wall + whole-process CPU + `VmHWM`, with a frozen registration and C6 review because it is a cross-binary comparison. Recorded as idea claim `pooled-division-equal-cores-i9`.
- **Within this hold for a successor (remaining 4.4 h):** the fused-kernel text regression is the rule-2 RESCUE target (the non-Open path's direct `Segmented` sink allocates `ll`/runs scratch beyond the unfused path's); and a streaming/seam-aware pool is the composition the production path needs.

- **Code pin for every result above:** `origin/preserve/decoder-composition-capability-20261202-c2ed63-code` at `7f666d7d6f1546f260ff24d7899c9b6ef38c9f67` (`research/decoder-composition/`). Master carries this log and `results/` only: the crate's ~100 `unsafe` sites have not had B5 review.

### V6 (appended before timing): equal-core pool *at the knee*, by corpus choice

- **Question:** the i9 argument rests on whether the pool's equal-core advantage survives at `w ≈ k*`, where the work bound ties. Wikidata cannot reach its knee on 4 vCPUs (k* = 7.08), but records (k* = 3.45) and random (k* = 3.98) sit at it with w = 3, and text (5.15) sits just above it.
- **Arms:** `prod_open_w3` vs `unfused_pool_t4`, `fused_pool_t4`; also `prod_open_w2` vs `unfused_pool_t3` (below the knee for comparison). n = 31 interleaved rounds, unpinned, warm, scale-4 corpora; same code pin.
- **Falsifier:** at w = 3 on records and random, the unfused pool's wall ratio CI upper is >= 1.00. Then the equal-core gain does not survive at the knee on this VM, and the derived i9 figure loses its main support.

**V6 result** (`results/2026-12-02-v6-knee-n31.txt`, n = 31; wall ratio [95% CI], then whole-process CPU ratio, unfused pool / fused pool):

| cores | corpus (k*) | position | unfused wall | fused wall | unfused CPU | fused CPU |
|---|---|---|---:|---:|---:|---:|
| 4 (w=3) | records (3.45) | at knee | 0.963 [0.930, 0.998] | 0.960 [0.929, 0.993] | 1.044 [1.022, 1.066] | 1.034 |
| 4 (w=3) | random (3.98) | at knee | 0.942 [0.912, 0.972] | 0.898 [0.866, 0.930] | 1.023 [1.003, 1.043] | 0.971 |
| 4 (w=3) | text (5.15) | below knee | 0.794 [0.752, 0.837] | 0.850 [0.813, 0.889] | 0.942 | 0.977 |
| 3 (w=2) | records | below knee | 0.864 [0.842, 0.887] | 0.906 [0.879, 0.934] | 0.996 | 1.048 |
| 3 (w=2) | random | below knee | 0.835 [0.804, 0.867] | 0.792 [0.759, 0.826] | 1.032 | 0.978 |
| 3 (w=2) | text | below knee | 0.719 [0.693, 0.746] | 0.762 [0.731, 0.794] | 0.936 | 0.973 |

**V6 verdict: falsifier not met.** At the knee the equal-core gain survives (wall upper bounds 0.998 and 0.972), but it shrinks to **4–6%** (unfused), as the work bound predicts. On these non-Open corpora the pool spends 2–4% *more* total CPU (each worker repeats Huffman setup and owns a whole-block scratch), so the remaining at-knee gain is reduced coupling, not removed work. On wikidata the pool also removes about 6–7% of total CPU (V5), so the two effects should add there; that is a hypothesis for the i9, not a measurement.

**Revised derived i9 range** (supersedes the single figure above, which divided by 10 cores against a control using 9): from 174.9 ms at the shipped 10T pinned plan, the at-knee coupling factor of 0.94–0.96 and wikidata's work factor of 0.93–0.94 give about **0.87–0.90x, about 153–158 ms (5.3–5.5 GB/s)**. Putting the reader core to work as well (10 pool threads) would push this towards the earlier ~141 ms. Both figures are derived; the i9 comparison is what settles it.
