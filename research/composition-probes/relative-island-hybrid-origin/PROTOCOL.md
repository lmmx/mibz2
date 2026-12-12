# Frozen Investigation Protocol: Obligation Decomposition and Hybrid Relative-Destination Origins for Island + Sparse-Count Evaluation

- **Investigation:** `decoder-composition--relative-island-hybrid-origin`
- **Mechanisms:** `island-obligation-factorial-decomposition`, `relative-seg-vectored-island-hybrid`
- **Base commit:** `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`
- **Status:** Frozen prior to collecting any timing or structural probe data.
- **Safety contract:** `#![forbid(unsafe_code)]`; standalone crate strictly inside `research/composition-probes/relative-island-hybrid-origin/`. Zero edits to root `src/`, root `Cargo.toml`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

## 1. Research Question and Prior-Attempt Positioning

PR #3053 and its physical i9-10900K readback (#3090, `2026-12-12-1544-inverse-i9.md`) demonstrated that a supplied island + sparse-count programme achieves **44.18 ms** (preregistered grouped `P`) and **26.21–28.89 ms** (exploratory `F`/`S`/`C`, with **0.4515 GB** idle-corrected IMC traffic on `C` vs **1.9333 GB** on `I`) on Wikidata ×4 (838,800,784 B) with real expansion, block + combined CRC-32/BZIP2, and ordered consumption. However, its reference constructor (`Lap::new` dense LF + `HashMap<Vec<u8>, usize>` interning + full-byte `Cursor::classify`) requires **2.88 s** for one copy and retains **301.33 MB** across ×4 (75.33 MB/copy).

### Closest Prior Attempts and How This Differs
- **`island-loans-i9` (#3053/#3090):** Measured `(R, dense)`, `(B, dense)`, `(I, dense)`, `(G, dense)`, and `(C/P/F/S, islands + sparse counts)`, leaving the **`(R, sparse counts)`** and **`(B, sparse counts)`** corners and the **`(h, min)` coalescing frontier** unmeasured.
- **`loan-residency` (#3101):** Certified exact output sizes via a 15.15M-run cyclic rank index before locating count sites; did not construct literal islands or an acquisition-to-delivery evaluator.
- **`rle-certified-packed-direct-out` (#2391/#2396, `2026-12-03`):** Falsified scalar `has_quad_fast` RLE1 scanning (10–11× slower than AVX2) and direct writes to a 900 KiB cold `out` buffer (58× L2 write-miss inflation) inside 4-lane Open, while showing zero-`memcpy` 32B-chunk `LONG` words + `PackedWord32` cut branch mispredicts 31–33%.
- **Distinct from live peer investigations:** Does not duplicate Pass 1 quartet-alphabet pruning / dictionary-code RLE1 summaries (`open-sparse-island-origin`), diagonal `L==F` / `Psi^4(Q)` run algebra (`diag-counts-anchor-islands`, `diagonal-psi4-count-and-island-origin`), count-seam-bounded fragment splitting with GF(2) CRC combination (`count-seam-relative-fragments`), or priority-cut deferred placement (`deferred-placement`).

## 2. Two-Part Frozen Design

### Part 1: Exact Obligation Factorial (`island-obligation-factorial-decomposition`)
Decompose the supplied evaluator of PR #3053/#3090 across all 431 pinned Wikidata blocks (209,700,196 decoded bytes ×1; 838,800,784 B ×4) by running the missing factorial corners on the exact same delivery contract (real expansion, `mibz2::crc::crc32`, combined stream CRC, wrapping little-endian `u64` fold `2207528678264994632`):
1. **`B_dense` vs `B_sparse`**: Raw pre-RLE1 pool (`0` ops) with dense `mibz2::rle::unrle` vs sparse count-site direct expansion.
2. **`R_dense` vs `R_sparse`**: One command per thin return (`h=16`, zero literal-island coalescing) with dense `unrle` vs **sparse count-site direct expansion**.
3. **`I_dense` vs `C_sparse`**: Coalesced literal islands + interned wide excursions (`h=8, min=8`, matching PR #3053) with dense `unrle` vs sparse count-site direct expansion.
4. **`(h, min)` Coalescing & Memory Frontier**: Sweep `(h, min) ∈ {(4,4), (8,4), (8,8), (8,16), (16,8), (16,16), (16,32), (32,8)}`, recording exact pair count, 32B command count, literal bytes, distinct wide-excursion bytes, logical programme bytes, and warm evaluation time.

**Frozen Decision Rule (Part 1):**
- Sparse-count effect: `R_sparse / R_dense` and `C_sparse / I_dense`.
- Island-coalescing effect *conditional on sparse counts*: `C_sparse / R_sparse`.
  - If `C_sparse / R_sparse >= 0.90`, literal-island coalescing is **SECONDARY** (<10% evaluation saving once sparse counts are separated).
  - If `C_sparse / R_sparse < 0.85`, literal-island coalescing carries an **INDEPENDENT DIVIDEND** (>15% saving beyond sparse count separation).

### Part 2: Paid Constructive Origins & Acquisition-to-Delivery Cost Ledger (`relative-seg-vectored-island-hybrid`)
All candidates start from the compressed `.bz2` bitstream and pay **every stage**: bitstream scan (`mibz2::block::read_item`), MTF/RLE2 (`mibz2::mtf::mtf` or run records), BWT / strip+endpoint construction, acquisition/coalescing (if any), emission, exact RLE1 expansion, block CRC-32/BZIP2, combined stream CRC, and ordered `u64` fold.

- **Paid Controls:**
  - `CTRL_MIBZ2`: Shipped `mibz2` (`OpenCells` / `LazyCells` + `mibz2::rle::unrle` + `mibz2::crc::crc32` + ordered fold) on the exact same pre-scanned `Symbols` and end-to-end bitstream.
  - `CTRL_REF_ISLAND`: PR #3053's reference dense LF (`Lap::new`) + `HashMap` interning + `Cursor::classify` + `Cursor::direct` + `crc32` + fold (all paid).
- **Paid Constructive Candidates (all `#![forbid(unsafe_code)]`, zero 301 MB persistent programme):**
  - **`C1_EPHEMERAL_OPEN_ISLAND` (Zero-HashMap Per-Block Ephemeral Island Acquisition):**
    Builds Open's strip elimination (`LIMIT = h`) to obtain `edges` + deduplicated padded `spelling` dictionary + `inline16` (**zero dense LF, zero `HashMap` interning, zero wide-excursion byte copying**). Walks the block cycle once into a recycled per-block ephemeral island buffer (~300 KiB/worker), coalescing short returns (`len < min`) into a block-local literal pool and referencing wide excursions (`len >= min`) directly inside Open's padded `spelling` buffer, recording sparse RLE1 stops on the fly, then immediately executing `Cursor::direct` + `crc32` + fold while L2/L3-hot.
  - **`C2_JOINT_ZEROTAPE_1L` (Zero-Tape Joint Acquisition + Direct-to-Out Emission):**
    Eliminates the literal pool, `ops` tape, and 900 KiB pre-RLE1 intermediate buffer completely. Walks Open's `edges` directly, emitting wide excursions via guarded 32-byte burst copies from padded `spelling` and short returns inline straight into final `out` with an inline RLE1 quartet trigger (plus block-level quartet-free fast path when max run count `< 4`, and exact fallback when any byte reaches `>= 4`).
  - **`C3_HYBRID_OPEN_REG_ISLAND` (Two-Level Hybrid: Open on Irregular/Non-Open, Excursion-Burst on Regular):**
    Routes the 198 non-Open/short blocks directly through `mibz2`'s existing compact path (`Segmented`), and on the 233 Open blocks separates irregular thin chains (evaluated inline without literal-pool duplication via `PackedWord32`-style direct emission) from long regular excursions (`>= min`, emitted via 32B guarded copies from padded `spelling`), testing selective block/region routing and measuring how much irregular-region cost remains.
  - **`C4_RELDEST_4L_SETTLED` (4-Lane Relative-Destination L2-Hot Segment Settlement Without Slab-Permute-Shift):**
    Preserves Open's 4-lane memory-level parallelism across `S = 16` stride-anchored segments (zero count-seam splitting, zero GF(2) CRC combine). Each lane emits its segment **once** directly into a recycled L2-hot relative-destination segment buffer (`~56 KiB`, applying in-place / fused AVX2 `unrle` strictly per L2-hot segment when non-quartet-free, with exact 4-byte inter-segment seam reconciliation!), computes exact settled final offsets via one `O(S)` prefix sum, and compares:
    - **`C4a_SETTLED_FLAT`**: one contiguous scatter into final `out` + whole-block `crc32` + fold (pricing contiguous placement explicitly),
    - **`C4b_UNPLACED_SLICE_LOAN`**: zero-copy ordered slice consumption by the reader directly from the `S` settled relative buffers (pricing the exact placement copy eliminated when the caller consumes ordered slices!), verifying exact byte parity and whole-block CRC.

## 3. Exactness, Guard, and Measurement Contract

- **Pinned corpus:** `wikidata.bz2` (`SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 B, 431 blocks, 209,700,196 decoded B, raw `SHA-256 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`, ×4 fold `2207528678264994632`).
- **Synthetic & adversarial guard suite (`cargo test --release`):**
  1. Empty/1B/2B/3B/4B/5B minimal blocks.
  2. RLE1 overlap hazards: `aaaa\0`, `aaaa\xff`, `aaaaa` (count byte equals repeated byte), `aaaabbbb` (adjacent quartets), `aaaaaaaaa` (9 identical bytes), `aaaa` at block tail with count `0`, and `aaaa` straddling every 4-lane segment seam (offsets `-3, -2, -1, 0, +1`).
  3. Periodic single-byte (`'A' * 500`, `'A' * 5000`) and 2-byte periodic (`"AB" * 2000`) blocks.
  4. High-entropy incompressible (pseudo-random PRNG) blocks exercising non-Open fallback.
  5. RLE1-dense blocks (10,000+ quartets) exercising buffer growth and peak memory accounting.
- **Measurement host & scope:** 2-vCPU Intel Xeon @ 2.30 GHz VM (`rustc 1.100.0`, `--release -C target-cpu=native`). VM timings are **development screens only** — no physical i9-10900K wall-time claim or production adoption claim is inferred from VM timings.
- **Repeats & statistics:** 1 exactness pass (byte-for-byte vs libbzip2/Python `bz2`) + 1 warmup + 5 interleaved rounds; report median, min, max, per-stage millisecond ledger, logical bytes moved, and peak/persistent scratch bytes.
- **Finite budget:** 60 minutes total VM wall time; stop once exactness passes on all 431 Wikidata blocks + synthetic guards and the complete Part 1 + Part 2 acquisition-to-delivery ledger is recorded.
