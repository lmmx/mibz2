# Frozen Experimental Protocol — `elastic-simd-boundary-stealing`

**Investigation:** `decoder-composition--elastic-simd-boundary-stealing`
**Mechanisms:** `exact-shift-simd-block-discovery`, `elastic-output-cap-symu8-stealing`
**Base pin:** `origin/master` (`ece864ec` / `e0a024fd` lineage; zero repository `src/` edits)
**Status:** FROZEN before any timed run (append-only; verdicts recorded against these rules without post-hoc retuning)

---

## 1. Research Question

The i9-10900K `tour-release` diagnostic (PR #3097, `2026-12-12-tour-release-readback.md`, `2026-12-12-1607-physical-issue.md`) proved that `BzReader`'s single serial scanner (151.37 ms CPU) starves 8 workers (+137.19 worker-ms receive wait), collapsing `Tour`'s 145 core-ms CPU win from 14.97 ms supplied wall saving to 1.27 ms live wall saving. Meanwhile, archived `pooled.rs` (`pooled-division-equal-cores-i9`, STOP) lost 1.138x wall / 1.50x RSS / 1.29x CPU at 10T because of (a) an unoverlapped scalar 64-pattern `block_magics` pre-pass (50 ms VM CPU), (b) `window = 4*W = 36` holding ~32.4 MiB of output buffers (> 20 MiB L3, causing +88.8 core-ms DRAM stall in `pool-contention-combined`), and (c) `Vec<u16>` symbol materialization and per-worker buffer bloat.

This investigation tests whether three orthogonal, fully paid mechanisms compose cleanly without any oracle or dedicated scanner thread:

1. **Exact-Shift AVX2 `vpshufb` 3-byte (and 2-byte) `BLOCK_MAGIC` Boundary Discovery + Zero-Alloc Header Pre-Validator** (`D3`/`D4` vs shipped `D0_pooled` and safe Rust `D1_safe32` / `D2_safe_pair`): maps each of the 8 bit-shifts `s in 0..8` to bit `1 << s` of a byte, computing `m_k = vpshufb(LO_k, v & 0xF) & vpshufb(HI_k, v >> 4)` so `m1 & m2 & m3` has bit `s` set **if and only if** `data[i..i+3]` equals the exact 3 interior bytes of `BLOCK_MAGIC` at shift `s` (zero cross-shift false positives, theoretical false-positive rate `8 / 2^24 = 1 / 2 MiB`).
2. **Compact `SymU8` Entropy Work Certificate** (`Vec<u8>` + sparse `patches_256: Vec<u32>` + `eob`, eliminating `Huff::decode_run`'s `u8 -> u16` widening flush and halving symbol-buffer size and AVX2 `build_bitmaps` input bandwidth: 32 symbols per 256-bit load instead of 16).
3. **Elastic Dual-Tier Output-Cap Work-Stealing (`EWS`)**: zero dedicated scanner thread; workers normally perform local zero-channel fused scan-to-invert under a tight L3-bounded output window (`out_window = W + 2` or `2*W`). When `out_window` fills (head-of-line slow block at `base`), instead of blocking on a condvar, workers opportunistically **steal** upcoming candidate blocks' entropy scans into compact `SymU8` packets (~58 KiB avg, ~15x smaller than a 900 KiB output buffer) up to `scan_ahead`. Verified in both whole-slice mode (`EWS_u8`) and bounded streaming `impl Read` sliding-window mode (`EWS_stream`, 2–4 MiB compressed buffer), across Stock (`C`) and `Flat+Tour` (`FT`), with exact bit-chain reconciliation and exact serial malformed-input fallback.

---

## 2. Exactness & Malformed-Input Contract (Hard Gate — Any Failure Invalidates the Arm)

Every tested arm must pass **100% parity**:
1. **Discovery completeness & exactness:** Every finder (`D0`..`D4`) must return the **exact same sorted `Vec<u64>`** of bit positions as a bit-by-bit reference scan on:
   - Pinned `wikidata.bz2` (11,854,933 B, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks) and `wikidata_x4.bz2` (47,419,732 B, 1,724 blocks).
   - Randomized buffers of lengths `[0, 5, 6, 7, 31, 32, 33, 63, 64, 65, 255, 256, 257, 4096, 65536]` across all 8 bit shifts `0..8`, with planted `BLOCK_MAGIC`, `END_MAGIC`, and near-miss 40-bit/47-bit prefixes.
   - Adversarial synthetic streams with high-density planted false `BLOCK_MAGIC`s (both failing and passing header pre-filter).
2. **`SymU8` exactness:** Must produce byte-identical decoded output and identical error kinds to shipped `Vec<u16>` on all 431 Wikidata blocks, synthetic `alpha == 258` blocks with dense symbol `256` occurrences (stressing `patches_256`), empty/1-byte/runt blocks, and malformed Huffman/RLE2 streams.
3. **End-to-end decoder exactness:** Every architecture (`BZ`, `P_wide`, `P_tight`, `EWS_u8`, `EWS_stream`) × `{C, FT}` must produce:
   - Exact decoded byte length (`838,800,784` B on `wikidata_x4.bz2`, `209,700,196` B on `wikidata.bz2`), exact SHA-256 and fold (`2207528678264994632`), matching `mibz2::decode` and independent Python `bz2`.
   - Exact error-kind parity with `mibz2::decode_parallel` on a malformed corpus (>= 24 cases: truncated header, truncated mid-block, corrupted block CRC, corrupted stream combined CRC, bad magic, randomised bit set, bad `orig_ptr`, bad `n_groups`, bad `n_sel`, bad Huffman code, run overflow, trailing garbage bytes, empty input, multistream mixed levels `BZh1`+`BZh9`, and valid streams with planted false `BLOCK_MAGIC`s inside payloads).

---

## 3. Frozen Hypotheses & Decision Rules

All timings on the 2-vCPU Xeon VM are **VM diagnostic measurements** (never presented as physical i9-10900K wall claims). All arms are built with fat-LTO (`-Copt-level=3 -Ccodegen-units=1`) in isolated `target/elastic-simd-boundary-stealing/` without modifying `src/`.

### H1 — Exact-Shift SIMD Discovery (`D4_avx2_shift3` vs `D0_pooled`, `D1_safe32`, `D2_safe_pair`, `D3_avx2_shift2`)
- **Dataset:** `wikidata_x4.bz2` (47.42 MB) + 16 MiB pseudo-random stream (incompressible worst case for false positives) + planted false-magic stress stream.
- **Repetitions:** 11 paired interleaved rounds (warm, 1 thread and 2 threads).
- **Pass criteria:**
  - `D4_avx2_shift3` single-thread throughput `>= 5.0x` `D0_pooled` (CPU time `<= 0.20x` `D0_pooled`) on `wikidata_x4.bz2`.
  - Raw SIMD hit rate on random 16 MiB `<= 1.0` candidate/MiB, and Header Pre-Filter rejects `>= 99%` of false magics before `Huff::build_into`.
  - Safe Rust `D1_safe32` / `D2_safe_pair` measured honestly alongside `D3`/`D4` to quantify the exact safe-vs-AVX2 cost delta.

### H2 — Compact `SymU8` Work Certificate vs Shipped `Vec<u16>`
- **Dataset:** `wikidata_x4.bz2` (1,724 blocks, 99,917,196 symbols) + synthetic `alpha == 258` stream.
- **Repetitions:** 9 paired interleaved rounds (single-threaded, warm).
- **Metrics:** Entropy scan CPU (header + Huffman decode + buffer flush), `build_bitmaps` + MTF-to-`FoldSink` CPU, total entropy-to-runs CPU, peak symbol-buffer bytes per block, and total bytes written/read across the scan-to-MTF boundary.
- **Pass criteria:** Exactness 100%, symbol-buffer footprint `<= 0.55x` `Vec<u16>`, and combined scan + MTF-front CPU `< 1.00x` shipped `Vec<u16>` (strictly cheaper or parity with 2x smaller memory footprint for stolen certificates).

### H3 — End-to-End Architecture Matrix (`BZ`, `P_wide`, `P_tight`, `EWS_u8`, `EWS_stream`) × `{C, FT}`
- **Dataset:** `wikidata_x4.bz2` (`838.8 MB`, 1,724 blocks).
- **Worker counts:** `W in {1, 2}` (non-oversubscribed on 2-vCPU VM for clean wall + CPU), plus `W in {3, 8}` (measuring exact process CPU, kernel CPU, `VmHWM`, `minflt`, per-thread `schedstat`, live buffer residency, head-of-line stalls, and stolen `SymU8` work certificates).
- **Repetitions:** 7 paired randomized rounds per cell (plus 3 quiet traced rounds collecting per-thread `schedstat` and scheduler counters).
- **Pass criteria:**
  - `EWS_u8` and `EWS_stream` eliminate `D0_pooled`'s discovery penalty (discovery CPU `< 1%` of total CPU) AND hold peak live output buffers at `<= W + 2` (cutting `P_wide`'s 8W peak RSS by `>= 15 MiB` and keeping peak output+`SymU8` working set well below `P_wide`).
  - `EWS_u8` / `EWS_stream` show strictly lower process CPU and `minflt` than `BZ`, lower RSS than both `BZ` and `P_wide`, and strictly fewer worker output-cap idle stalls than `P_tight` when `out_window = W + 2`.
  - `FT` (`Flat+Tour`) preserves its full CPU reduction inside `EWS_u8` / `EWS_stream` without scanner starvation.

### H4 — Trace-Driven 8W / 9W i9-10900K Starvation & L3-Residency Model (Explicitly Labelled Modelled Projection)
- **Method:** Record exact per-block `(scan_ns, invert_C_ns, invert_FT_ns, raw_bytes, syms_bytes, out_bytes)` across all 1,724 blocks of `wikidata_x4.bz2`, scale scan and invert times to match the archived i9-10900K `tour-release` totals (`151.37 ms` scan, `1184 ms` C / `1039 ms` T worker CPU), and replay exact discrete-event schedules for `BZ(8W+1S)`, `P_wide(9W, win=36)`, `P_tight(9W, win=11)`, and `EWS_u8(9W, out=11, ahead=18)` on the exact 1,724-block sequence.
- **Purpose:** Quantify head-of-line stall recovery, peak live L3 bytes (output + `SymU8`), and worker-saving transfer under realistic block-size variance (`runt` vs `900 KiB` full blocks) without making unmeasured i9 wall claims.

---

## 4. Finite Budget & Stop Conditions

- **Compute budget:** <= 35 minutes wall on this 2-vCPU VM for all builds, parity tests, benchmarks, and analysis.
- **No workstation submission:** This investigation does NOT touch `bench/workstation-queue.txt` or `src/`, and queues no i9 run.
- **Honest STOP/MIXED reporting:** If `SymU8` fails to beat `Vec<u16>` on CPU, or if `EWS_u8` fails to beat `P_tight` on head-of-line stalls or overhead, record the exact falsification honestly without altering frozen criteria.
