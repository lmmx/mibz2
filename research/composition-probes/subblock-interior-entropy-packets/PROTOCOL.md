# Frozen Pre-Data Protocol: Sub-Block Interior Bit-Clock Certification & Per-Group Gated Entropy Acquisition

Investigation: `decoder-composition--subblock-interior-entropy-packets`
Mechanisms: `streaming-subblock-prefix-pipelined-handoff` (narrowed), `within-block-interior-clock-vs-speculative-seam`
Base commit: `origin/master` (`6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`)
Status: **Frozen before any timing measurement.** Local VM exploration only (no root `src/` edits, no workstation queue slot, `#![forbid(unsafe_code)]` across the entire crate).
Effort budget: <= 90 minutes wall-clock inside the active custody window (ending before 18:39 UTC).

## 1. Scientific Motivation & Relation to Prior Work

Physical i9-10900K evidence (PR #3097, `2026-12-12-1607-physical-issue.md`) proved that 8-worker `BzReader` is pinned to a `151.37 ms` serial scanner floor, swallowing `91.5%` of sentinel-tour worker CPU savings (`-145 core-ms` -> only `-1.27 ms` wall live vs `-14.97 ms` supplied). Where cross-block `BLOCK_MAGIC` discovery cannot help (single-block/few-block files, head-of-line stragglers, or strict sequential streams), breaking the serial entropy wall requires either:
1. **Collective within-block bit-clock certification** to locate exact selector-run bit boundaries in parallel before decoding symbols (Persistent I's `2026-12-12-1542-independent-zeroes.md` and `2026-12-12-1604-independent-loans.md` proved every active Wikidata table has zero-cut quotient $|Z| \le 14$, fitting a state map in 16 bytes so adjacent maps compose with one `pshufb`, at `44.51` table bytes per payload byte, with *"no elapsed-time claim"*), or
2. **Reducing the physical cost of shipped Huffman acquisition itself** (dissecting exact sub-stage costs of `block::read_item_with_scratch` and testing per-group usage-gated table construction where `src/block.rs` currently gates `K=2`/`K=3` only on block-wide `n_sel` rather than per-group selector usage `group_sel[g]`).

This investigation does **not** re-derive Persistent I's intra-selector quotient algebra or duplicate concurrent cross-block `BLOCK_MAGIC`/hungry-worker/Huffman-MTF-fusion investigations. Instead, it delivers:
1. The **first fully paid native executable and SIMD `pshufb` pricing** of zero-cut / fixed-byte / nibble bit-clock certification (`ZC8`, `FN4`, `FB8`), charging every byte and cycle of quotient construction, transition-table construction, parallel prefix reduction/propagation, selector-boundary extraction, and exact interior Huffman decoding; and
2. A **complete sub-stage dissection** of shipped `block::read_item_with_scratch` and a controlled paired test of **per-group usage-gated `K`-tier & `SubLut`-skipping table construction** (`S_gated`).

## 2. Exact Semantic Contract

- **Inputs:**
  - Primary corpus: canonical `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `11,854,933 B`, `431` blocks, `12` streams, `24,979,299` symbols, `189,117` coalesced selector runs, `209,700,196 B` decoded, raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).
  - Guard corpora (deterministic `examples/ab gen` scale 2): `text.bz2`, `runs.bz2`, `records.bz2`, `random.bz2`.
  - Adversarial malformed-input suite (>= 16 fixtures): bad block magic, randomised flag, bad `orig_ptr`, zero symbols, bad `n_groups`, bad `n_sel`, bad selector MTF, bad code-length delta/range, oversubscribed/incomplete Huffman code (`BadHuffmanCode`), selector overrun (`SelectorOverrun`), truncated header/selector/lengths/payload (`Truncated`), bad block CRC, bad stream combined CRC, trailing garbage, empty input.
- **Exactness invariant (Rule 0 — mandatory):**
  - Every decoding variant must produce **bit-for-bit identical** symbol streams (`syms: Vec<u16>`), exact `bit_pos` endpoints, and exact decoded bytes (`SHA-256` verified against `mibz2::decode`) on every block of all 5 corpora.
  - Every bit-clock variant (`ZC8`, `FN4`, `FB8`) must recover **100% of coalesced selector-run bit intervals** (`start_bit`, `end_bit`, `sym_count`) matching ground-truth serial `Huff::decode_run` on every block where the quotient fits its state bound (and cleanly fall back to exact serial `Huff::decode_run` on any block exceeding the state bound or encountering `BadHuffmanCode`/`Truncated`/`SelectorOverrun`, preserving exact `ErrorKind` parity on all malformed inputs).
  - `#![forbid(unsafe_code)]` across the entire crate (using safe `#[target_feature(enable = "ssse3")]` / `avx2` value-based SIMD intrinsics if supported safely by `rustc 1.99.1`, verified differentially against portable scalar on every table and block).

## 3. Planned Arms & Variants (Frozen Before Measurements)

### Part I: Within-Block Bit-Clock Interior Certification (Native Paid Pricing)
All arms use **31-byte (`<= 248`-symbol) `u8` micro-blocks flushed to `u32`**, eliminating cyclic mod-16 count ambiguity while keeping each monoid step strictly in 16-byte `[u8; 16]` vectors (`next_state` + `sym_count`):
- **`S0` (control):** Shipped-equivalent `B=10, K<=3` canonical Huffman scanner (`block::read_item_with_scratch` semantics, exact BMI2 `decode_run` parity) with exact sub-stage timers (`header_sel`, `code_lens`, `build_lut`, `decode_run`, `flush_u16`).
- **`ZC8` (Persistent I 8-bit zero-cut monoid, portable + SIMD `pshufb`):**
  - Quotient $Z$ of states reachable after a `0`-bit (plus root; `|Z| <= 15`, state `15` = `EOB/BAD`).
  - `255`-key zero-terminated lookup table (`255 x 32 B = 8,160 B/table`), handling `0xFF` long-ones crossings explicitly.
  - Full paid pass: `build_quotient + build_255_table + chunk_reduce(P threads) + prefix_scan + boundary_locate + interior_Huff_decode(P threads)`.
- **`FN4` (Competing L1d-tiny 4-bit nibble zero-cut monoid, portable + SIMD `pshufb`):**
  - Same exact quotient $Z$ (`|Z| <= 15`), but cuts capped at 4 bits (`15` keys x `32 B = 480 B/table`, all 6 tables = `2.88 KiB` L1d-resident, `17x` fewer table entries to construct than `ZC8`!).
- **`FB8` (Competing branchless fixed-byte 32-state monoid, portable + SIMD `vpshufb`):**
  - Advances a fixed aligned byte (`data[i]`, zero bit-shifting, zero `leading_zeros`, zero `0xFF` branch!) over the full length-quotient $Q$ (up to `32` states via dual-lane 16-byte `pshufb` + blend), charging `build_quotient + build_256_table + byte_reduce(P threads)`.
  - First run a full **quotient-cardinality census** across all active tables of all 5 corpora (`|Z|`, `|Q|`, `EOB`-distinguished vs length-only) to record exact coverage before timing!

### Part II: Shipped Scanner Sub-Stage Dissection & Per-Group Usage-Gated Table Construction
- **`S_gated` (Per-Group Usage-Gated `Huff::build_into`):**
  - Counts exact per-group selector usage `group_sel[g]` during `read_selectors` (zero extra pass — `runs` already visits every run!).
  - Gates `build_pairs` (`group_sel[g] >= P_TH`), `build_triples` (`group_sel[g] >= T_TH`), and `SubLut` construction (`group_sel[g] >= S_TH`) **per individual group** rather than block-wide `n_sel`.
  - Preserves 100% identical symbol stream and `ErrorKind` parity on all valid and malformed inputs.

## 4. Measurement Method & Frozen Decision Rules

- **Builds:** Both `default` (`-C opt-level=3`) and `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), pinned `rustc 1.99.1`.
- **Timing:** Paired alternating rounds (`n = 11` per corpus/mode), `CLOCK_THREAD_CPUTIME_ID` + wall clock, both `WARM` and `COLD64M` (64 MiB buffer flush between rounds), pinned via `taskset` for 1T; `P = 1, 2` threads for parallel bit-clock scaling.
- **Cache/Instruction Attribution:** Deterministic Valgrind Callgrind (`--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=20971520,20,64`, matching i9-10900K L1d/L3 geometry) on representative large Wikidata blocks and multi-corpus slices (`Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bcm`).
- **VM vs Target-Machine Distinction:** All VM timings are explicitly labelled exploratory 2-vCPU Xeon VM measurements, never i9-10900K wall claims. Analytical break-even core counts $P^*$ and Callgrind i9-L3 geometry counts are explicitly labelled derived models.

### Decision Rules (Frozen)
1. **Rule 0 (Exactness):** Any symbol, `bit_pos`, decoded SHA-256, or malformed `ErrorKind` mismatch = **FAIL / VOID** until fixed.
2. **Rule 1 (Bit-Clock Within-Block Certification — `ZC8` / `FN4` / `FB8`):**
   - Measure fully paid 1T CPU ratio (`build + scan + interior_decode` / `S0`), parallel 2T wall ratio vs `S0`, Callgrind `Ir`/`D1mr`/`DLmr` ratios, and derived break-even core count $P^*$.
   - **VIABLE** if best bit-clock achieves 2T wall $\le 0.85\times S_0$ on large Wikidata blocks (or $P^* \le 8$ with Callgrind `DLmr` $\le 1.5\times S_0$);
   - **OBSTRUCTION (SCOPED STOP)** if 1T total CPU exceeds $4.0\times S_0$ or $P^* > 8$ even under native SIMD `pshufb` (naming exact dominant cost: quotient/table build vs per-byte LUT traffic vs second-pass decode).
3. **Rule 2 (Per-Group Usage-Gated `Huff::build_into` — `S_gated`):**
   - **PASS** if `S_gated / S0` median CPU $\le 0.985\times$ on `wikidata` (95% bootstrap/t CI strictly $< 1.000$) in both `default` and `JCC-32B` builds with no guard corpus $> 1.005\times$;
   - **STOP** otherwise (quantifying exact `Huff::build_into` share and per-group ceiling).
