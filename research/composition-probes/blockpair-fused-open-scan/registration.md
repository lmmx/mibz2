# Pre-Data Registration: `decoder-composition--blockpair-fused-open-scan`

- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Investigation ID:** `decoder-composition--blockpair-fused-open-scan`
- **Lease session:** `ffb4570b0d3c` (acquired `2026-12-02T19:51:19Z`, expires `2026-12-02T21:51:19Z`)
- **Mechanisms:** `blockpair-l1-gated-fused-huff`, `direct-avx2-mtf-slot4-open`
- **Pinned base (`origin/master`):** `6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Provenance (`--draws-on`):**
  - `research/composition-probes/wide-overlaid-pipelined-open/REPORT.md@6a73ae9697d801135c444e661de3f4f6cc1530ec`
  - `docs/notebook/2026-12-02-scanner-u16-two-lane/README.md@6a73ae9697d801135c444e661de3f4f6cc1530ec`
  - `research/composition-probes/parallel-fused-open-pipeline/INVESTIGATION.md@6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Owned path:** `research/composition-probes/blockpair-fused-open-scan/` (zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`).
- **Safety invariant:** `#![forbid(unsafe_code)]` across the entire probe crate (`0` new `unsafe`).
- **Finite local budget:** `<= 75` minutes active wall time, `0` workstation runs, `0` new spend, hard departure before `2026-12-02T21:15Z`.

---

## 1. Frozen Question & Mechanistic Hypotheses

In the merged state-of-the-art fused decoder (`wide-overlaid-pipelined-open`, `V2b_L16_S8_E2a_W4`), `Scan+P1` (`Huffman + MTF + Open Pass 1`) accounts for **57.0%–58.1% of total retired instructions** on `keyed_r13` (`107.55M / 188.86M Ir`) and `open_mid_rn` (`125.13M / 215.23M Ir`), and `44.3%` on `open_low_rn`. Meanwhile, two known gaps remain open on `master`:
1. **Single-lane Huffman serial latency:** `fused_huff` decodes one block at a time along a ~13-cycle bitstream dependency chain, even though parallel magic-indexed block discovery (`SafeF4`/`Avx2`) already exposes random-access `(start_bit, end_bit)` to every block. Prior two-lane serial scanner work (`2026-12-02-scanner-u16-two-lane`) proved that zero-selector-boundary 2-lane `u32` K=3 cuts Wikidata scan CPU by `-8.4%..-11.4%` (`0.886–0.923x`) when active tables fit in 32 KiB L1d (`<= 8` tables across the pair), and that `!multi` 2 KiB `u16` tables (`24 KiB` for 12 tables < 32 KiB L1d) cut `records`/`random` by `-12.3%..-26.0%` (`0.740–0.889x`), while explicitly leaving **per-block L1d-gated adaptive 2-lane inside a fused chunk pipeline** untested.
2. **`StreamOpenSink` / `Slot4` & `text` bailout boundary waste:** In `V2b_L16_S8_E2a_W4`, `StreamOpenSink::flush_chunk` passes `None` for `chunk_end_pos` on every 256-run batch (forcing `push_batch_slot8` to re-scan every run summing `pk & 0x00FF_FFFF` to test `NO_MARK` on the entire first half of every block), and routes dense `text` blocks (`est_syms >= 0.32 * max_len` or 1-chunk bailout) through `KeepMaxRuns -> expand_maxruns_to_ll -> Segmented` (`+16%..+23%` regression vs `C0_ship`) instead of switching `V2MaximalSink` straight into `BlockRoute::Column` (`flush_chunk_column_avx2`, zero `maximal` materialization, zero `expand_maxruns_to_ll`).

**Question:** Can composing:
- **M1 (`blockpair-l1-gated-fused-huff`):** L1d-table-gated (`used_tables_a + used_tables_b <= L1_GATE`) safe 2-lane interleaved K=3 `u32` Huffman streaming (with automatic 1-lane solo fallback above `L1_GATE` so 6-table `text` never thrashes L1d, plus a `!multi` compact `2 KiB` `u16` uniform-table 2-lane/1-lane fast path for `records`/`random`), AND
- **M2 (`direct-avx2-mtf-slot4-open`):** exact-span zero-rescan `Slot4` Pass 1 + direct `ColumnDirect` zero-replay `text` bailout (eliminating `KeepMaxRuns -> expand_maxruns_to_ll`),
on top of `OverlaidAos6` (`E2a`) + `Walk4` cut paid end-to-end CPU/Ir below `V2b_L16_S8_E2a_W4` on Open-regime and guard corpora, and does **dual live `StreamOpenSink` streaming (`A2`/`A3`)** beat or lose to **compact `u8` `SymBuf` staging with a single live `OutQ16` (`A4`)** on L2/L3 cache residency and peak heap?

---

## 2. Frozen Controls & Arms (All Paid End-to-End, `#![forbid(unsafe_code)]`)

Every arm charges 100% of: magic discovery (when parallel/block-pair), header & Huffman table build, Huffman decode, MTF/run emission, admission/bailout/chimeric fallback, Open or Segmented BWT construction + walk, RLE1 expansion, CRC32 verification, and output delivery.

1. **`C0_ship`**: Verbatim `mibz2::decode` (`t = 1`) / `BzReader::parallel(2)` (`t = 2`).
2. **`C0_v2b`**: Verbatim `wide-overlaid-pipelined-open` `V2b_L16_S8_E2a_W4` (`1-lane` `fused_huff` + `StreamOpenSink` + `Slot4` + `OverlaidAos6` + `Walk4`).
3. **`A1_stream_fix`**: `1-lane` `fused_huff` + exact-span zero-rescan `Slot4` Pass 1 + direct `ColumnDirect` zero-replay `text` bailout + `OverlaidAos6` + `Walk4`. (Isolates M2 cleanly before adding M1.)
4. **`A2_bp_u32_stream`**: L1d-table-gated (`used_tables_a + used_tables_b <= 8`) safe 2-lane interleaved K=3 `u32` Huffman streaming directly into dual `StreamOpenSink`s + `A1_stream_fix` (`DirectColumn` bailout + exact-span `Slot4` + `OverlaidAos6` + `Walk4`).
5. **`A3_bp_hybrid_u16`**: `A2_bp_u32_stream` + `!multi` compact `2 KiB` `[u16; 1024]` uniform-table fast path (2-lane when both blocks are `!multi` since `12 * 2 KiB = 24 KiB < 32 KiB` L1d; 1-lane `!multi` `u16` when solo).
6. **`A4_bp_u8_staged`** (L2-residency & `1.00x`-Open-heap control): Same L1d-gated 2-lane interleaved Huffman (`u32` K=3 + `!multi` `u16`), staging each pair's decoded symbols into compact `u8` `SymBuf` (`Vec<u8>` + sparse `Vec<u32>` `pos256`), then feeding a **single** `V2MaximalSink` + `OpenCore` kernel sequentially for Block A then Block B (`0` dual-`OutQ16` L2 contention).

*(Stage 1 development may test `L1_GATE` sensitivity `{8, 10, 12}` and codegen spill fixes in `drive_pair_*_safe` before freezing Stage 2 confirmation binaries; every variant and its raw output is preserved append-only.)*

---

## 3. Frozen Exactness & Adversarial Conformance Gate (Rule 0 — Mandatory Before Timing)

Every arm must pass `0` failures against `mibz2::decode`:
1. **All 11 deterministic corpora** (generated via `fused_scan_mtf::corpora` + `/usr/bin/bzip2 -9`, pinned SHA-256):
   - Primary Open-regime (4): `keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn`.
   - Guards (7): `text`, `records`, `random`, `runs`, `pattern`, `onebyte`, `open_low_rn_runts`.
2. **Adversarial valid streams:** `alpha258_patch` (symbol 256 in both single-lane and 2-lane pair!), `cross_chunk_run`, `multistream_4x`, `false_magic_8x`, `chimeric_open_to_random`, `chimeric_open_to_text`, `boundary_block_sizes` (`n = 1, 2, 17, 255, 256, 1000, 32767, 32768, 32769`), plus odd/even block-count pairing (`1, 2, 3, 4` blocks) and mixed-table-count pairs (one `!multi` + one `multi`, one `<=4`-table + one `6`-table).
3. **All 13 malformed/corrupt/truncated/bad-CRC/trailing-data streams:** exact `ErrorKind` parity vs `mibz2::decode`.
4. **Safety & lint:** `#![forbid(unsafe_code)]`, `cargo clippy --release --all-targets -- -D warnings` clean, `cargo fmt --check` clean.

---

## 4. Frozen Measurement & Decision Rules

- **Builds:**
  - `default`: `-C opt-level=3 -C codegen-units=1 -C target-cpu=native`
  - `jcc32`: same + `RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`
- **Cache regimes:** `WARM` and `COLD64M` (`64 MiB` L3 eviction buffer touched at 64B stride before each arm).
- **Repeats & Validity:** `n = 11` paired rotating rounds on primary corpora (`n = 7` on guards), 2 warmup rounds discarded, measuring steal-free `CLOCK_THREAD_CPUTIME_ID` (`t = 1`) and wall `Instant` (`t = 1, 2`). Report median ratio (`cand / C0_v2b` and `cand / C0_ship`), 95% deterministic bootstrap CI (2,000 resamples), `wins/n`, and `IQR/med <= 0.08` validity flag (`VALID` vs `VOID`; all raw rows retained).
- **Deterministic Callgrind & Disassembly:** Valgrind Callgrind with exact i9-10900K L1d (`32 KiB 8-way`), L2 (`256 KiB 4-way`), and 8W-slice L3 (`2 MiB 16-way`) simulation, splitting `Huff_A2`, `Huff_A3`, `MTF`, `Pass1_Slot4`, `Induced_E2a`, `Wire`, `Walk4`, `RLE1_CRC`, and `Other`. Plus `objdump -dC` audit of `drive_pair_u32_safe` and `drive_pair_u16_safe` (instructions, stack spills, `0 vzeroupper`).
- **Frozen Decision Criteria:**
  - **Rule 0 (Exactness & Safety):** 100% PASS required.
  - **Rule 1 (Primary Open-Regime Gain):** Best candidate arm achieves `CI_hi < 0.96` (`>= 4%` speedup vs `C0_v2b`) on `>= 2/4` primary Open corpora in `VALID` `JCC-32B COLD64M` AND `CI_hi <= 1.00` on `4/4`, with `2 MiB L3 DLmr <= 1.05x C0_v2b`.
  - **Rule 2 (Guard & `text` / Uniform-Table Rescue):** Zero guard regression `> 1.03x` vs `C0_v2b` across all 7 guard corpora in `VALID` `JCC-32B COLD64M`, AND cuts `text` `>= 10%` vs `C0_v2b` (`CI_hi <= 0.90`, resolving `#2316`'s standalone `text` bailout tax) AND cuts `records`/`random` `>= 5%` (`CI_hi <= 0.95`) via `!multi` `u16` 2-lane.
  - **Rule 3 (Memory & Honest Scope):** Report exact per-worker peak scratch bytes and `VmHWM` for every arm; distinguish `<= 1.01x` persistent-Open-heap arms (`A1`, `A4`) from dual-`OutQ16` arms (`A2`, `A3`). VM timings are explicitly diagnostic (not i9-10900K C6 adoption evidence).
