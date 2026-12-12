# Investigation: L1d-Budgeted Multi-Lane Interleaved Entropy Acquisition & AVX2 Block-Boundary Discovery

- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Investigation ID:** `decoder-composition--budgeted-multilane-entropy`
- **Mechanisms:** `l1d-budgeted-multilane-huff-scan`, `avx2-nibble-magic-discovery`
- **Pinned base (`origin/master`):** `e78dad843053b7cc7f9e03add59fc19fc8e70cb2`
- **Draws on (provenance):**
  - `e78dad843053b7cc7f9e03add59fc19fc8e70cb2:docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md`
  - `e78dad843053b7cc7f9e03add59fc19fc8e70cb2:docs/notebook/2026-12-02-scanner-u16-two-lane/README.md`
  - `e78dad843053b7cc7f9e03add59fc19fc8e70cb2:research/parallel-bitstream-scan/INVESTIGATION.md`
  - `e78dad843053b7cc7f9e03add59fc19fc8e70cb2:research/composition-probes/pool-vs-reader-regime/README.md`
  - `e78dad843053b7cc7f9e03add59fc19fc8e70cb2:src/huff.rs`
- **Host / toolchain (local VM diagnostic, NOT physical i9-10900K):** 2-vCPU Intel Xeon @ 2.30 GHz (AVX2, BMI1, BMI2, LZCNT, POPCNT, 32 KiB L1d), Linux x86_64, `rustc 1.100.0`, `cargo 1.100.0`, Valgrind Callgrind (`--cache-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=20971520,16,64`), `objdump`.
- **Budget:** <= 1.5 active hours on local VM compute; zero edits to root `src/`, `Cargo.toml`, or `bench/workstation-queue.txt`; no workstation spend.

---

## 1. Frozen Pre-Data Contract (Recorded Before Implementation & Data)

### 1.1 Motivation & Unclaimed Niche
The physical sentinel experiment (`2026-12-12-1607-physical-issue.md`, PR #3097) proved that on the 10-core i9-10900K (8 workers, 32 slots, Wikidata ×4), absorbing-sentinel touring saves `145` core-ms of worker CPU yet only `1.27 ms` of wall time under live scanning (`157.12 -> 155.65 ms`) versus `14.97 ms` with supplied symbols (`143.65 -> 128.57 ms`). The single serial scanner burns `151.37 ms` CPU and leaves workers starved in `JobRecv` by `+137.19` worker-ms (`103.16` worker-ms empty queue before last issue).

Existing parallel-scheduling and fusion lines address cross-thread scheduling (`streaming-parallel-entropy-reader`, `idle-worker-speculative-entropy-helping`, `sparse-seed-hungry-entropy`) and vertical single-lane `Huff -> RLE2 -> MTF` fusion (`fused-huff-rle2-mtf-acquisition`), while Persistent I investigates algebraic intra-selector zero-cut bit composition (`Z <= 14`) and pending-word seams. **None of these attack the horizontal serial data-dependency chain inside `Huff::decode_run` itself** (`r.buf -> lut[idx] -> shlx`, ~5–6 cycles/lookup per stream) or the `3.35 GB/s` scalar `F4` block-discovery tax (`+3.0%..+6.6%` when run inline).

Prior two-lane interleaving (`dead-end #81`, `dead-end #96`) showed that interleaving two blocks' `B=10` `u32` root LUTs (`C2L_u32_hlp`) already cut Wikidata scan CPU to `0.9076x` (`-9.24%`, 16/17 wins) and beat or matched control on all 5 guard corpora, failing **only** on 6-table `text` (`0.9806x` vs `<= 0.940x`) because `2 × 6 × 4 KiB = 48 KiB > 32 KiB L1d`, while uniform `B=9` (`24 KiB`) hurt skewed corpora (`+4.6%..+7.8%` lookups, up to `24x` slow exits) and inline `F4` discovery added `+3.0%..+6.6%`.

### 1.2 Hypothesis & Mechanisms
1. **Heterogeneous per-table L1d-budgeted LUT sizing (`l1d-budgeted-multilane-huff-scan`):**
   - `read_selectors` already yields the exact per-table selector count `sym_count[g]` for every group `g in 0..6` **before** any Huffman LUT is built.
   - Assigning each active table `g` its own root width `B_g in {10 (4 KiB), 9 (2 KiB), 8 (1 KiB)}` from a strict per-block LUT budget (e.g., `14 KiB/block` = `3,584 u32`, or `12 KiB/block` = `3,072 u32`) packed contiguously in one flat arena keeps **two concurrent 6-table blocks strictly inside `24–28 KiB <= 32 KiB L1d`** (and cuts `A2` table-build entries by up to `41.7%` on 6-table blocks), while giving the hottest tables full `B=10, K<=3` lookup width.
   - Inside each coalesced selector run `(g, n)`, the table slice and shift `sh = 64 - B_g` are loop-invariant (`shrx` under BMI2 takes 1 cycle, identical to fixed `shr $54`). Lanes advance selector runs independently without cross-lane barriers, inline `SYM256` and `SUB_PTR` without aborting the paired batch, and stage directly into `SymBuf { bytes: Vec<u8>, pos256: Vec<u32> }` (zero `Vec<u16>` widening).
2. **AVX2 vectorised 48-bit `BLOCK_MAGIC` discovery (`avx2-nibble-magic-discovery`):**
   - **Stride-2 bijection theorem:** Every 48-bit `BLOCK_MAGIC` (`0x3141_5926_5359`) starting at bit `b` (`b + 48 <= 8 * len`) has `q = 2 * (1 + b / 16)` (even, `q + 4 <= len`) and `d = 16 - (b % 16) in 1..=16` such that `b = 8q - d`, uniquely fixing the 4 aligned bytes `data[q..q+4]` to one of **16** target `u32` patterns.
   - Partitioning those 16 patterns into 8 pairs (1 bit/pair in an 8-bit `vpshufb` mask), a 5-nibble (`b0_lo, b0_hi, b1_lo, b1_hi, b2_lo`) or 6-nibble (`+ b2_hi`) AVX2 Bloom filter checks **16 probes / 32 compressed bytes per iteration** with `<= 0.021%` / `0.0025%` per-probe false-positive rate (`vpmovmskb & 0x5555_5555`), cutting inline discovery tax from `~3.5%` (`F4`) to `< 1%` with zero helper thread.

### 1.3 Arms & Controls (Frozen Before Implementation)
- **Discovery axis (Axis A):**
  - `F0_ref`: bit-by-bit reference finder (ground truth for exactness).
  - `F4_scalar`: shipped stride-4 `chunks_exact(32)` + 8 KiB `[u64; 1024]` bitset (`BLOCK_MAGIC` only, `#![forbid(unsafe_code)]`).
  - `F_avx2_5n`: AVX2 stride-2 5-nibble `vpshufb` filter (32 B/iter, 16 probes/iter).
  - `F_avx2_6n`: AVX2 stride-2 6-nibble `vpshufb` filter (32 B/iter, 16 probes/iter).
  - `F_avx2_6n_64b`: 2× unrolled 64 B/iter OR-coalesced branch (`F_avx2_6n`).
- **Entropy acquisition axis (Axis B, all `#![forbid(unsafe_code)]` core + BMI2 safe wrappers, exact bit-chain reconciliation and malformed-input parity):**
  - `S0_shipped_u16`: verbatim `src/huff.rs` + `src/block.rs` (`B=10`, `Vec<u16>`).
  - `S1_shipped_u8`: matched single-lane `B=10` staging directly into `u8` `SymBuf`.
  - `S2_unbudget_b10_2L`: uniform `B=10` 2-lane interleaved (`u8` `SymBuf`; reproduces 48 KiB L1d spill on 6-table `text`).
  - `S3_uniform_b9_2L`: uniform `B=9` 2-lane interleaved (`u8` `SymBuf`; reproduces lookup inflation on skewed tables).
  - `M1_budget14k_2L`: heterogeneous L1d-budgeted (`14 KiB/block` = `3,584 u32`, `28 KiB` for 2 lanes) 2-lane interleaved (`u8` `SymBuf`, discovery excluded to isolate core A2+A3).
  - `M2_budget12k_2L`: heterogeneous L1d-budgeted (`12 KiB/block` = `3,072 u32`, `24 KiB` for 2 lanes) 2-lane interleaved (`u8` `SymBuf`, discovery excluded).
  - `M3_budget14k_2L_paid`: `M1` **fully paid** with inline `F_avx2` discovery + exact bit-chain reconciliation + exact serial malformed-input fallback.
  - `M4_budget12k_2L_paid`: `M2` **fully paid** with inline `F_avx2` discovery + exact bit-chain reconciliation + exact serial malformed-input fallback.
  - `M5_budget8k_3L_paid`: 3-lane interleaved (`8.5 KiB/block`, `25.5 KiB` for 3 lanes), fully paid with inline `F_avx2` + reconciliation (tests 3-lane ILP vs 15-GPR register pressure).
  - Prospective rescue slot (`M6+`): e.g., `!multi`-aware budget weights, `B=10` single-lane fallback on `n_sel < 64` runt blocks, or `B=10/9` adaptive single-lane on 6-table blocks. Logged append-only before timing.
- **Pipeline / Crossover Axis (Axis C):**
  - Multi-threaded 2-core parallel scan (`2 × M_best_paid` vs `2 × S1_paid` vs `1 × S0`) and ordered `BzReader`-style pipeline (`1` scanner running `S0` vs `M_best_paid` feeding workers, plus `W` self-scanning workers comparing 1-lane vs 2-lane per worker) on pinned Wikidata (`×1` / `×4`) and `text.bz2`, charging discovery, validation, reconciliation, memory traffic (`VmHWM`), and final consumption (`mibz2::decode` SHA-256 parity).

### 1.4 Corpora, Split & Exactness Suite
- **Primary corpus:** Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `11,854,933 B -> 209,700,196 B`, 431 blocks, 12 streams):
  - **Dev split:** `blocks[0..215]` (census, ablation, rescue).
  - **Held-out split:** `blocks[215..431]` (reserved strictly for confirmation).
- **Guard corpora (`ab gen --scale 4`):** `text`, `runs`, `records`, `random`, `pattern`, `onebyte`.
- **Adversarial & malformed suite:** exhaustive finder matrix (`2 magics × 8 shifts × 4 alignments × 4 fills × lengths 0..64` + stripe splits + 1 MiB random stress), planted 48-bit `BLOCK_MAGIC` inside a valid block's Huffman payload, mixed-level multi-stream + empty stream, `alpha == 258` (`SYM256`), truncated streams, bad magic, randomised bit, bad `orig_ptr`, bad selector, bad code length, oversubscribed Huffman code, selector overrun, bad block/stream CRC, trailing garbage — verifying exact `mibz2::Error { kind, block, bit }` parity.

### 1.5 Frozen Decision Rules
- **Rule 0 (Mandatory Exactness & Safety):** 0 failures across all finder proofs, all 7 corpora (symbol-for-symbol and byte-for-byte parity), planted false-positive magic, and malformed-input error parity; 0 `vzeroupper` in the hot Huffman decode loop (`objdump -dC`).
- **Rule 1 (Discovery Gate):** `F_avx2` achieves `>= 2.0×` throughput over `F4_scalar` on `wikidata.bz2` and `text.bz2` (warm & cold), reducing inline discovery share to `<= 1.2%` of single-thread scan CPU.
- **Rule 2 (Primary Paid Scan Gate — Held-Out Confirmation):** On held-out Wikidata (`blocks[215..431]`) AND full `text.bz2`, the winning fully paid L1d-budgeted multi-lane scanner (`M*_paid`) must satisfy:
  1. Held-out Wikidata paid CPU `<= 0.920×` vs `S0_shipped_u16` and `<= 0.940×` vs matched `S1_shipped_u8` in BOTH `BASE` and `JCC-32B` builds (`n = 11` paired alternating rounds), with deterministic Callgrind (`D1=32 KiB`) confirming `D1mr` `<=` unbudgeted `S2_unbudget_b10_2L`;
  2. `text.bz2` paid CPU `<= 0.940×` vs `S0_shipped_u16` and strictly beating unbudgeted `S2_unbudget_b10_2L` (`<= 0.970×`) with Callgrind confirming lower `D1mr`;
  3. No guard corpus (`runs`, `records`, `random`, `pattern`, `onebyte`) regresses `> 1.020×` vs `S1_shipped_u8`.
  - Any failure on Rule 2 yields an immediate, honest **SCOPED STOP** (or one justified append-only rescue tested on dev split before held-out confirmation), preserving exact Callgrind `Ir`/`D1mr`/`DLmr` and timing tables as durable evidence.
