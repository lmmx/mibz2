# Protocol: `decoder-composition--packed32-limit-l2-overlay-open`

- **Investigation ID:** `decoder-composition--packed32-limit-l2-overlay-open`
- **Programme:** `decoder-composition` (non-exclusive entry; `frontier/claims/decoder-composition.toml`)
- **Mechanisms:**
  1. `direct-packed32-adaptive-limit-open` (**M1**): Direct `PackedWord32` (`[u8; 32]`, `1..=31 B` inline, byte 31 = `len` or `0xFF`) emission inside `endpoint::induced_aos6` (`INLINE_P32 = 31`, eliminating `inline16`, `lens`, `build_words32`, and keeping `17..=31 B` words out of `spelling`) co-designed with re-optimized Open `LIMIT` (`L ∈ {4, 6, 8, 10, 12, 16, 20, 24, 32}`).
  2. `lifetime-overlaid-zero-memset-open-arena` (**M2**): Exact phase-disjoint scratch overlaying sharing ONE persistent zero-memset worker `shared_u16: Vec<u16>` across Phase 1–2 (`OutQ16`, operating natively on `&mut [u16]` with right-sized chunk stride `512` vs `1024`) and Phase 3–4 (`arena.tape`), eliminating `#2462`'s separate `arena.tape` allocation and shrinking worker scratch to fit 8–10 workers inside Comet Lake's 20 MiB L3.
  3. `bounds-free-padded-chase-composed-open` (**M3**): Power-of-2-safe masked `edges[(jj[i] & mask) as usize]` inside `chase_batch::<K>` (removing all `K` per-step bounds checks under `#![forbid(unsafe_code)]`, verified via `objdump`), tuned across `K ∈ {8, 12}`, `A ∈ {32, 64}`, `SLAB ∈ {8, 16} KiB`, `Single` vs `Dual2` `PackedWord32` leaf, and composed inside `#2436`'s L3-bounded zero-handover pool (`cap8`, LIFO hot reuse, `<= 64 KiB` inline small-stream bypass, calibrated `SegGate` + `ColumnDirect`).
- **Frozen:** 2026-12-04 (prior to collecting any timed data).
- **Base commit:** `15b8d1b3` (`origin/master`).
- **Draws on (provenance only):**
  - `docs/journal/2026-12-03-composition-transfer/results.md` (`#2422`, physical i9-10900K transfer screen: `#2391` wins 1T `0.821x` [1,059 vs 1,289 ms] and 4T `0.931x` vs shipped, collapses 8/10/12T `1.079/1.180/1.227x` past 20 MiB L3)
  - `research/composition-probes/denser-anchor-quadspell-cycle-pool/REPORT.md` (`#2391`)
  - `research/composition-probes/rle-certified-packed-direct-out/REPORT.md` (`#2434`, `PackedWord32` + inline 32B-chunk `LONG`, `-31%..-33%` Bcm)
  - `research/composition-probes/zero-outq-forward-dense-anchor/REPORT.md` (`#2462`, eliminates `1.55 GB` per-block `OutQ16` `memset(0)`)
  - `research/composition-probes/zero-handover-high-concurrency-pipeline/REPORT.md` (`#2436`, L3-bounded pool `cap8`, `-35%..-55%` parallel RSS)
  - Physical i9 findings: `1950f77f` (Comet Lake 20 MiB L3 cliff), `#2457` (`packed-word16-production-port` STOP: `PackedWord16` alone fails without cycle-tape + inline `LONG`), `a96aada8` (`bench-coop-policy-smt`: SMT sibling contention linear past physical cores; 8 trimmed L3-resident workers dominate).

---

## 1. Scientific Question

Physical i9-10900K experimentation (`#2422`, `1950f77f`, `#2457`, `bench-coop-policy-smt`) established two binding constraints on the path from `4.80 GB/s` (`174.9 ms`) toward `10 GB/s` (`83.9 ms`) on Wikidata ×4:
1. Breaking the `140 ms` serial Huffman ceiling requires zero-handover parallel block decoding (`#2391`: `1,059 ms` 1T on i9 = `-17.9%` vs shipped).
2. Scaling zero-handover decoding to 8–10 physical cores on Comet Lake requires keeping **both** per-worker hot working set (`edges + OutQ16 + tape + dict`) and the bounded ready-output ring inside the `20 MiB` shared L3 (while keeping hot random-access tables as close to the `256 KiB` private L2 as possible).

On real pinned `wikidata.bz2` (`431` blocks, `209.7 MB`, `233` full Open blocks), `w ∈ 5..=16` is only `7.4%` of thin runs (`1.04M` runs) yet accounts for **`35.9%` of all retained rows `m`** (`9.34M / 26.02M`). Previously, PR #2382 found lowering `LIMIT < 16` regressed on `C1_v2b` (`INLINE = 16`, coupled 4-lane walk) because longer words spilled past `16 B` into `libc::memcpy`. Meanwhile, `#2434` (`PackedWord32` + inline 32B-chunk `LONG`), `#2462` (`V6_priv_hot_outq`, `+934 KiB/worker` -> `2,532 KiB/worker`), and `#2436` (L3-bounded `cap8` pool, `2.3–2.4 MiB/worker`) were each built in isolation at fixed `LIMIT = 16` with separate `inline16`, `lens`, `words32`, `outq_buf`, and `arena.tape` allocations and `K` per-step bounds checks in `chase_batch`.

**Frozen question:**
1. When `PackedWord32` (`1..=31 B` inline + zero-`memcpy` 32B-chunk `LONG`) is emitted **directly inside `endpoint::induced_aos6`** (removing `inline16`, `lens`, `build_words32`, and `17..=31 B` `spelling` entries), does the optimal Open `LIMIT` shift below `16` (shrinking `m`, `edges` toward `256 KiB` L2, `OutQ16`, `chase_batch`, and `spell_cycle`) or above `16` (shrinking `A6b`), and what is the exact stage-by-stage cost trade-off (`scan_p1`, `pass2_wire`, `induced_aos6`, `phase_a_chase`, `phase_b_spell_rle_crc`) across `L ∈ {4, 6, 8, 10, 12, 16, 20, 24, 32}` on real pinned `wikidata.bz2`?
2. Does exact lifetime overlaying of `(OutQ16, arena.tape)` onto ONE zero-memset `shared_u16: Vec<u16>` (with right-sized `512`-rank vs `1024`-rank chunks) plus direct `PackedWord32` cut worker Open heap by `>= 25%` (`~2,550 KiB -> <= 1,850 KiB`) while preserving or beating `#2462`'s zero-memset CPU/L2/L3 win?
3. Does power-of-2-safe bounds-check-free `chase_batch::<K>` (`edges[(jj[i] & mask) as usize]`) composed with M1 + M2 inside `#2436`'s L3-bounded zero-handover pool beat `#2391`, `#2434`, `#2462`, and `#2436` on both paid Wikidata CPU/wall (`1T`, `1t_cold16`, `par2`) and simulated 8W-L3 (`L2_256K`/`L3_2M` Callgrind) + isolated-process `VmHWM` (`1/4/8/10/12T`), with zero guard regressions under `#![forbid(unsafe_code)]`?

---

## 2. Exact Semantics, Safety & Scope Contract

- **Safety:** `#![forbid(unsafe_code)]` across the entire standalone decoder library (`src/lib.rs` and all library modules). `unsafe` is permitted strictly in `src/main.rs` for POSIX `clock_gettime(CLOCK_THREAD_CPUTIME_ID / CLOCK_PROCESS_CPUTIME_ID)`.
- **Scope:** Standalone crate under `research/composition-probes/packed32-limit-l2-overlay-open/` plus one delta under `frontier/deltas/`. Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.
- **Exactness:** Every arm must produce bit-for-bit identical decoded bytes (verified by full-output SHA-256) against `mibz2::BzReader` on every corpus and thread count, AND identical `ErrorKind` on all malformed/adversarial inputs (empty, bad header, truncated, bad block magic, bad block CRC, bad stream CRC, bad `orig_ptr`, bad Huffman code, false magic inside compressed payload, multistream concatenation, trailing garbage).

---

## 3. Pinned Corpora

All corpora live in scratch storage outside the git tree; SHA-256 pins verified before Stage 0:
- **Primary real corpus:** `wikidata.bz2` (`431` real Wikidata blocks, `209.70 MB` decoded, compressed SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).
- **Callgrind real Wikidata window:** `w00.bz2` (window 0 of `bench/wikidata.json`, real Open Wikidata blocks for deterministic Valgrind Callgrind `L2_256K` and `L3_2M` simulation).
- **Guard panel (`examples/ab gen ... 4`):**
  - `text.bz2`: `dfdb0c7c4c1fc17ec6f317c4be87aba1cfbc9aa3fc25a6ef81779f56e13b034c` (`15.88 MB` raw, non-Open fallback)
  - `records.bz2`: `ff8b5f6ed3dd44459908a01a588f6979b2544c6a444c9520741a2aa96c391f8c` (`9.60 MB` raw, `ColumnDirect`)
  - `random.bz2`: `10d444e6204289af739688e54a348940d7915957172ea65035b08b72dfdc3f18` (`8.00 MB` raw, `ColumnDirect`)
  - `runs.bz2`: `af3be4d130faf312fe087baee037ca0d802dcf9cd6aefeefe9d9373b25a92fb8` (`10.00 MB` raw, 1-block run guard)
  - `pattern.bz2`: `0f07e2a274b9189677c0f22fd3fc8d15f17324b1f49e651a321239321d4e1407` (`19.60 MB` raw, periodic Open guard)
  - `onebyte.bz2`: `22924f5b3187645f97653ae4923df14d2597816c2e57f2c7228bc844119c4a9e` (`20.00 MB` raw, 1-block extreme RLE guard)

---

## 4. Controls & Experimental Stages

### Matched Controls
- `C0_ship`: shipped `mibz2::BzReader` (1T `new`, multi-T `parallel`).
- `C1_2391_orig`: `#2391` `V2_a32_k12_dual2inl` (`L = 16`, `inline16 + lens`, eager `out.resize(bound+16, 0)` in `out`, separate `arena.tape`).
- `C2_defoutq_p32`: deferred `OutQ16` in `out` (`#2462 C2_defoutq`) + `PackedWord32` + inline 32B-chunk `LONG` (`#2434 V3B`, `L = 16`, post-hoc `build_words32`).
- `C3_v6_priv_p32`: persistent `934 KiB` private `outq_buf` (`#2462 V6_priv_hot_outq`) + `PackedWord32` + inline 32B-chunk `LONG` (`#2434 V3B`, `L = 16`, separate `arena.tape`).

### Staged Execution Plan (Finite Budget: <= 2.5 h total, <= 20 min benchmark compute)
- **Stage 0 (Dissection & `LIMIT` Landscape under Direct `PackedWord32`):**
  - Implement direct `PackedWord32` emission in `endpoint::induced_aos6` (`INLINE_P32 = 31`, zero `inline16`/`lens`/`build_words32`).
  - Run exact per-stage anatomy & timing (`scan_p1`, `pass2_wire`, `induced_aos6`, `phase_a_chase`, `phase_b_spell_rle_crc`) on real pinned `wikidata.bz2` across `L ∈ {4, 6, 8, 10, 12, 16, 20, 24, 32}`, recording `m`, `ns`, `dict_words`, `long_pct` (`>= 32 B`), `edges_KiB`, `words32_KiB`, `spelling_KiB`, and per-stage CPU ms.
  - Select top 2 `LIMIT` values (`L_low`, `L_opt`) plus `L = 16` for Stage 1.
- **Stage 1 (Mechanisms M2 + M3 Ablations & Callgrind/Objdump Audit):**
  - Implement M2 (`shared_u16: Vec<u16>` overlaying native-`u16` `OutQ16` and `arena.tape`, testing `CHUNK_512` right-sized arena vs `CHUNK_1024` vs `0 B`-extra-heap `Slot4OutqNoClear`).
  - Implement M3 (power-of-2-safe bounds-check-free `chase_batch::<K>`, audited in `objdump` for 0 inner-loop bounds checks; test `K ∈ {8, 12}`, `A ∈ {32, 64}`, `SLAB ∈ {8, 16} KiB`, `Single` vs `Dual2` `PackedWord32` leaf).
  - Run deterministic Valgrind Callgrind (`--I1=32768,8,64 --D1=32768,8,64 --LL=262144,8,64` [`L2_256K`] and `--LL=2097152,16,64` [`L3_2M`], `--branch-sim=yes`) on real `w00.bz2` (`cold16` 16-slot rotating ring).
- **Stage 2 (Dual-Build Confirmation, Guards, Parallel L3-Bounded Pool & `VmHWM`):**
  - Build BOTH `default` (`cargo build --release`) and `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`).
  - Paired interleaved benchmarks (`COLD64M`, reporting both elapsed wall `Instant` and steal-free CPU `clock_gettime`, median, paired bootstrap 95% CI, IQR/median, win counts):
    - `1T` (`n = 7`) and `1t_cold16` (`n = 7`) on real `wikidata.bz2`
    - `par2` L3-bounded zero-handover pool (`n = 7`) on real `wikidata.bz2`
    - Guard panel (`n = 5`, `COLD64M`) across all 6 guards (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`)
    - Isolated-process `VmHWM` peak RSS at `t ∈ {1, 4, 8, 10, 12}` on real `wikidata.bz2` and `text.bz2` (comparing `#2391` pool vs `#2436` `v_pool` vs our composed M1+M2+M3 L3-bounded pool).

---

## 5. Frozen Decision Rules

- **Rule 0 (Exactness & Safety — Mandatory):** `0` unsafe in decoder library, `100%` SHA-256 parity across all corpora/arms/threads, `100%` malformed `ErrorKind` parity, `cargo test --release`, `clippy -D warnings`, `fmt --check` clean. Any failure aborts verdict.
- **Rule 1 (Primary Paid CPU & Composition Win):**
  - **PASS:** Composed winner beats `C1_2391_orig` disjointly (`CI_hi < 0.990` on real `wikidata.bz2` `1t_cold16` & `par2` CPU in both `default` and `JCC-32B`), AND beats `C2_defoutq_p32` (`CI_hi <= 0.985`) OR achieves CPU parity-or-better (`<= 1.000`) vs `C3_v6_priv_p32` while cutting peak Open worker heap by `>= 25%` (`<= 1,850 KiB` vs `~2,550 KiB`) and reducing `L3_2M` misses.
  - **PARTIAL:** Clear win on a subset of criteria (e.g., `-25%..-40%` worker heap & `L2`/`L3` misses at neutral CPU, or `1T` win with `par2` neutral); record exact mechanism and scoped obstruction.
  - **STOP:** Fails to improve CPU or worker L2/L3 footprint over `C2_defoutq_p32` / `C3_v6_priv_p32`.
- **Rule 2 (Memory & L3 Footprint):** Peak Open worker heap `<= 1,850 KiB` (`>= 25%` below `C3_v6_priv_p32`); isolated-process `8–12T` `VmHWM` on `wikidata.bz2` strictly below `#2391` and `<= 1.01×` of `#2436` `v_pool`.
- **Rule 3 (Guards):** `0/6` `VALID` guard regressions (`CI_lo > 1.03` on CPU vs `C2_defoutq_p32`) across both builds.
- **Rule 4 (Hardware Transfer Honesty):** All VM timings are 2-vCPU Xeon diagnostics only; physical Core i9-10900K elapsed wall scaling remains **`UNKNOWN`** until run on the i9 workstation. If Rules 0–3 pass, freeze a ready-to-wire physical i9 transfer specification (`PHYSICAL_PLAN.md`) without modifying root `src/` or `bench/workstation-queue.txt`.
