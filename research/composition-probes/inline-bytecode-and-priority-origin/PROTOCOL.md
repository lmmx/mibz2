# Prospective Investigation Protocol: `decoder-composition--inline-bytecode-and-priority-origin`

- **Investigation ID:** `decoder-composition--inline-bytecode-and-priority-origin`
- **Programme:** `decoder-composition`
- **Base pin:** `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`
- **Mechanisms:**
  1. `inline-literal-excursion-id-bytecode` (**Part A**)
  2. `header-priority-partial-piece-origin` (**Part B**)
- **Draws on (provenance only):**
  - `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/island-loans-i9`
  - `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/loan-residency`
  - `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:docs/journal/2026-12-08-exchange/interventions/2026-12-12-1640-inverse-priority.md`
  - `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:docs/journal/2026-12-08-exchange/interventions/2026-12-12-1652-inverse-relocation.md`
- **Safety & Scope:** 100% `#![forbid(unsafe_code)]` across the entire research crate. Zero modifications to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`. Local VM diagnostic evidence only (no physical i9 timing claim and no production adoption claim).

---

## 1. Research Question

1. **Part A (`inline-literal-excursion-id-bytecode`):** Can an **inline-literal + compact excursion-ID bytecode** (`IB`) — storing only reused wide excursions (`width > h`, `len >= min`) in an L2-hot dictionary (`dict_pool`, ~13.8 MB/copy vs 39.1 MB/copy) and inlining single-use literal islands and sparse RLE1 count opcodes sequentially into one byte stream — cut `island-loans-i9`'s 301.3 MB logical programme footprint by `>= 30%`, pull 9-worker grouped `P` rotation residency below `#3101`'s 20 MiB L3 threshold without changing worker count or grouping, and preserve direct-to-output evaluation speed? Furthermore, when acquired **without dense `LF` or `HashMap`** directly from paid MTF `Runs` (via `Open`-style interval exchange and via block-local ephemeral streaming), what is its complete acquisition-to-delivery cost ledger against both reference `island-loans-i9` preparation and shipped `mibz2` (`OpenCells`/`LazyCells` + AVX2 `unrle` + `crc32`)?
2. **Part B (`header-priority-partial-piece-origin`):** On real compressed `.bz2` bits across all 431 Wikidata blocks, what is the complete paid acquisition-to-delivery cost ledger of Persistent III's 16:40/16:52 **header-priority selector ranking + scattered entrance acquisition + anonymous MTF queue binding + descending-root priority pieces with vertex-attached RLE1 corrections and linear GF(2) CRC combination + late relocation**, compared directly against full serial `read_item + mtf + Open + unrle + crc32`? Which computational obligations actually disappear, and which survive or relocate?

---

## 2. Exact Construction Contracts

### Corpus & Parity Targets
- **Primary corpus:** Pinned `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks: 233 large blocks `>= 500 KiB` + 198 runts, 209,706,557 pre-RLE1 bytes, 209,700,196 post-RLE1 bytes; ×4 = 838,800,784 bytes, ordered u64 fold `2207528678264994632`).
- **Adversarial & edge-case unit suite:** Empty/1-byte/single-run/alternating/all-256/periodic/overlapping `aaaa` runs (count = 0, 1, 255; `aaaa aaaa`; missing count `RunUnfinished`; corrupt CRC; `orig_ptr >= n`; multi-stream), plus synthetic irregular/random blocks where `Open` declines.

### Part A Arms
- **`IS_ref` (Matched `island-loans-i9` reference):** Exact `(pool, ops, stops)` format from `research/composition-probes/island-loans-i9` (`h = 8`, `min = 8`, 32-byte guarded copies, sparse count stops). Timed in both **supplied evaluator** mode and **full paid reference acquisition + evaluation** mode (`dense LF` + `HashMap` + `classify` + `attach`).
- **`IB_std` (Inline-Literal + Compact Excursion-ID Bytecode, `(h=8, min=8)`):**
  - `dict_pool`: deduplicated wide excursions (`width > 8`, `len >= 8`) + 32-byte guard.
  - `dict_meta`: `(offset: u32, len: u32)` per excursion ID.
  - `stream`: sequential byte stream:
    - `0x00..=0x7F`: inline literal run of `tag + 1` (`1..=128`) bytes immediately following in `stream`.
    - `0x80..=0xDF`: 2-byte short excursion ID `((tag & 0x3F) << 8) | next_byte` (`0..16,383`).
    - `0xE0`: extended `u32` excursion ID (exact fallback for blocks with `>= 16,384` distinct excursions).
    - `0xF0`: sparse RLE1 count opcode followed by 1 byte `count: u8` (fills `count` copies of `out[i - 1]`).
    - `0xF1`: long literal run followed by `u16` length + literal bytes.
  - Zero separate `stops` array; zero literal islands in `dict_pool`; zero 32-byte chunk explosion in `stream`.
- **`IB_run` (Zero-HashMap Paid Run-Exchange `IB` Acquisition, global & block-local streaming):**
  - Replaces dense `LF` (`Vec<(u32, u32, u8)>`) and `HashMap<Vec<u8>, usize>` with a direct paid run-space interval exchange (`limit = 8`) directly on `mibz2::runs::Runs` (already produced by `mtf_runs`) to obtain deduplicated wide excursions + `edges[0..m]`, then walks `edges[0..m]` (`m` ~ 10× smaller than `n`), coalesces literal islands directly into `stream`, emits compact 2-byte excursion IDs for `len >= 8`, and inserts `0xF0 count` stops via fast 4-equal-byte tracking on the emitted stream.
  - Evaluated both as **global programme** and as **block-local ephemeral streaming** (one reusable per-worker scratch, zero 301 MB global footprint).
- **`Shipped` (Paid `mibz2` control):** Paid `mibz2` `OpenCells` (on admitted blocks) / `LazyCells` (on declined blocks) + AVX2 `rle::unrle` + `crc32` + ordered fold, measured in the same binary and process.

### Part B Arms (Paid Header-Priority & Descending-Root Relocation Ledger)
Directly from compressed `corpora/wikidata.bz2` bits:
1. **`Serial_Full` (Baseline):** Paid `mibz2::block::read_item` + `mibz2::mtf::mtf` (and `mtf_runs`) + `OpenCells`/`LazyCells` + `unrle` + `crc32` + ordered fold.
2. **`Prio_Header_50` / `Prio_Header_75` (Persistent III 16:40 + 16:52 Paid Pipeline):**
   - **Stage B1 (Header & Priority Ranking):** Exact bzip2 header parse (symbol map, Huffman coding tables, selector MTF) + `H = 2^(-len(RUNA)) + 2^(-len(RUNB))` smoothed score + top-50% / top-75% selector partition.
   - **Stage B2 (Scattered Entrance Acquisition & Anonymous Queue Binding):** Exact serial Huffman bit-boundary scan to locate the disjoint early regions + anonymous MTF queue with fresh-touch F-ordinals and late name deletions (measuring exact wall/CPU ns, exact MTF shift count, and exact entrance object bytes).
   - **Stage B3 (Early Unplaced Priority Pieces + Vertex-Attached RLE1/CRC):** Construct unplaced pieces from disclosed edges, resolve `D = Psi^4(I(aaaa))` disjoint count chains into vertex-local `(F[y]` copies of `L[y])` corrections, compute per-piece `(Δ, peak_excess, zero-init GF(2) CRC32)` before placement.
   - **Stage B4 (Late Relocation & Assembly):** Settle remaining undisclosed edges, relocate pieces into final order, combine GF(2) CRCs algebraically, and verify exact byte-for-byte & fold parity against `Serial_Full`.

---

## 3. Frozen Decision Rules (Pre-Data)

- **Rule 0 (Exactness & Safety Gate):** 100% `#![forbid(unsafe_code)]`; `0` mismatches across all 431 Wikidata blocks (209,700,196 B ×1; 838,800,784 B ×4; fold `2207528678264994632`; all block & combined CRCs) and 100% pass on all synthetic edge & malformed-input unit tests.
- **Rule 1 (Programme Footprint & #3101 20 MiB L3 Residency):** `IB_std` PASSES the residency gate iff ×4 logical programme bytes drop by `>= 30%` vs `IS_ref` (`<= 210 MB` vs `301.33 MB`) AND 9-worker grouped `P` rotation windows exceeding 20 MiB (`20,971,520` B) drop from `915/916` to `0/916` (or `< 5%`).
- **Rule 2 (Supplied Evaluator Speed, VM paired shuffled rounds):** `IB_std` PASSES evaluator parity iff paired median `IB_std / IS_ref <= 1.05` across tested worker counts (1T and 2W on 2-vCPU VM) with real expansion, CRC, and ordered fold.
- **Rule 3 (Paid Acquisition-to-Delivery Ledger):** Measure `IB_run` (both acquisition speedup vs `IS_ref` dense prep, and total paid `IB_run` vs `Shipped`). Promote paid `IB_run` as a net win iff total paid `IB_run / Shipped <= 0.95`; otherwise record the exact stage-by-stage obstruction ledger showing whether intermediate bytecode materialisation is dominated by direct emission.
- **Rule 4 (Paid Header-Priority Partial-Piece Ledger):** Pass for cheap early initiation iff `Prio_Header_50` early entrance acquisition takes `< 0.50x` full serial `read_item + mtf` AND total `Prio_Header_50` (early + late + relocation) `<= 1.05x` `Serial_Full`; otherwise record the exact quantitative obligation ledger (bit-boundary discovery tax, MTF shift tax, relocation tax) proving which obligations refuse to disappear.
