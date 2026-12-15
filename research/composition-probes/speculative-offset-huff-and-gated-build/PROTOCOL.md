# Frozen Pre-Data Protocol: Speculative Offset-Parallel Multi-Step Huffman Execution & Per-Group Usage-Gated Table Construction

- **Investigation ID:** `decoder-composition--speculative-offset-huff-and-gated-build`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `speculative-offset-parallel-huff-decode`, `per-group-usage-gated-huff-build`
- **Pinned base (`origin/master`):** `4d9f74d85` (includes production `u8` compact symbol handover `#3399` and `pooled.rs`)
- **Draws on (provenance):**
  - `src/huff.rs` (`B=10, K<=3` canonical root LUT + `SubLut`, compact `u8` `SymBuf` sink)
  - `src/block.rs` (`read_selectors`, `read_lengths`, `PAIR_GATE_SEL`/`TRIPLE_GATE_SEL`, BMI2 `decode_runs`)
  - `research/composition-probes/budgeted-multilane-entropy/INVESTIGATION.md` (`#3196` two-regime Pareto law & L1d ceiling)
  - `research/composition-probes/tile-mask-through-worker/README.md` (`#3167` boundary-mask recovery overhead)
- **Safety & Scope:** `#![forbid(unsafe_code)]` across 100% of decoder logic (only `#[target_feature(enable = "bmi2")]` safe leaf wrappers matching `src/block.rs` under `#![deny(unsafe_op_in_unsafe_fn)]`). Zero edits to repository production `src/`, root `Cargo.toml`, or `bench/workstation-queue.txt`.
- **Host & Evidence Boundary:** Local 2-vCPU Intel Xeon @ 2.30 GHz Linux VM (`AVX2/BMI1/BMI2/LZCNT/POPCNT`, 32 KiB L1d, 256 KiB L2), `rustc 1.100.0`, `cargo 1.100.0`, plus deterministic Valgrind Callgrind (`--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=20971520,20,64`) and `objdump -dC`. All timings are **VM diagnostics only**, never physical i9-10900K measurements.
- **Budget:** <= 90 active minutes local VM compute; 0 workstation spend; custody deadline `2026-12-15T15:41:58Z`.
- **Status:** Frozen before any timed benchmark execution.

---

## 1. Research Question & Physical Motivation

Production `src/huff.rs` (`B=10, K<=3` canonical Huffman decoding into compact `u8` `SymBuf`) is bound on every core by two distinct physical costs:
1. **Serial loop-carried dependency chain (`decode_run`, ~75-80% of scan CPU):** Every lookup executes `idx = buf >> 54` (1c) -> `e = lut[idx]` (4c L1d load) -> `buf <<= (e & 15)` (1c BMI2 `shlx`), creating a 6-cycle serial dependency per lookup while leaving ~11 of 12 L1d load slots per step idle. Prior cross-block 2-lane interleaving (`#3196`) hid part of this latency (-10..-22%) at the cost of doubling active tables to `48 KiB > 32 KiB L1d` on 6-table `text` blocks (3.4x-4.4x more L1d misses). Prior 8-24 lane AVX2 gather (`dead-end #109`) inflated `Ir/sym` from 11.9 to 13.0+.
2. **Block-wide table construction gating (`read_block_header` / `Huff::build_into`, ~15-20% of scan CPU):** `src/block.rs` gates `K=2` (`n_sel >= 64`) and `K=3` (`n_sel >= 1024`) only on block-wide `n_sel`, building full `K=3` + `SubLut` tables even for tables used by only a handful of selectors.

**Hypothesis:**
1. **Speculative offset-parallel multi-step Huffman execution (`speculative-offset-parallel-huff-decode`):** Using the *exact existing* 4 KiB L1d-resident `Huff::lut` (zero extra table compilation, zero L1d table multiplication, working inside every single 50-symbol selector run), issuing speculative parallel next-offset loads `lut[(buf >> (54 - d)) & 1023]` for the dominant bit-advance widths `d` alongside `e0 = lut[buf >> 54]` — with 100% branchless `cmov` no-op fallback on `multi` tables and 4-step fixed-stride (`+0, +8, +16, +24`) chains on `!multi` uniform tables — can collapse two or four serial L1d latency steps into one dependency cycle and materially cut paid scan CPU.
2. **Per-group usage-gated table construction (`per-group-usage-gated-huff-build`):** Counting exact per-group selector usage `group_sel[g]` inside `read_selectors` (zero extra pass) and gating `K=2`, `K=3`, and `SubLut` construction per individual table `g` eliminates wasted build work with zero symbol or error divergence.

---

## 2. Exactness & Malformed-Input Contract (Rule 0 — Mandatory)

Every arm must pass before timing:
1. **Exact symbol & endpoint parity:** Bit-for-bit identical `SymBuf` (`bytes` + `pos256`), exact `bit_pos` endpoints, and byte-identical full decoded output (`SHA-256` verified against production `mibz2::decode`) across:
   - Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 24,979,299 symbols, 209,700,196 decoded bytes; dev split `blocks[0..215]`, held-out split `blocks[215..431]`, and `x4` = 1,724 blocks, 838,800,784 bytes).
   - Guard corpora (`ab gen --scale 4`): `text.bz2`, `runs.bz2`, `records.bz2`, `random.bz2`, `pattern.bz2`, `onebyte.bz2`.
2. **Adversarial & malformed parity:** Exact `ErrorKind` parity with `mibz2::decode` on synthetic `alpha == 258` (`SYM256`), `min_len == 1`, `max_len == 20`, empty input, bad magic, randomised flag, bad `orig_ptr`, bad `n_groups`, bad `n_sel`, bad selector, bad code length, oversubscribed code, selector overrun, truncated header/payload, bad block/stream CRC.
3. **Codegen audit (`objdump -dC`):** `0` `vzeroupper` in hot decode loops; confirm `shlx`/`cmov` emission and inspect stack spills.

---

## 3. Experimental Arms (Attempt 1)

All arms emit directly into production-identical compact `u8` `SymBuf { bytes: Vec<u8>, pos256: Vec<u32> }` and charge 100% of header parse, selector decode, code-length decode, table build, Huffman decode, and chunk flushing:
- **`S0_stock` (Control):** Verbatim production `src/huff.rs` + `src/block.rs` compact `u8` scanner (`PAIR_GATE_SEL = 64`, `TRIPLE_GATE_SEL = 1024`, BMI2 `decode_run`).
- **`G1_per_group_gate`:** Isolates per-group `group_sel[g]` gating of `K=2`, `K=3`, and `SubLut` construction (threshold sweep on `wikidata` dev split only before held-out confirmation).
- **`P1_spec4_7_10`:** Branchless 4-way `{7, 8, 9, 10}` speculative 2-step `multi` + 4-step fixed-8 (`+0, +8, +16, +24`) chain on `!multi`.
- **`P2_spec3_8_10`:** Lean 3-way `{8, 9, 10}` branchless speculative 2-step `multi` + 4-step fixed-8 (`+0, +8, +16, +24`) / 3-way `{7, 8, 9}` on `!multi`.
- **`P3_spec_adaptive`:** Per-table adaptive speculation mode chosen for free at `build_into` (`Fixed8x4`, `SpecSingle7_9`, `SpecMulti8_10`, `SpecMulti7_10`, `SpecMulti6_9`, `Stock`).
- **`P4_spec_3step`:** 3-step speculative lookahead / 5-step fixed-8 `!multi` chain (stress-testing the latency-vs-issue-width trade-off).
- **`P5_combined`:** Best speculative decoder + `G1_per_group_gate`, also composed end-to-end with production `mibz2` (`front_avx2_u8` + `OpenCells` + RLE1 + CRC) on `wikidata` x1 / x4 and guards.
- **Rescue slot (`Attempt 2+`):** Logged append-only in this protocol before timing if Attempt 1 exposes a clear attackable implementation cost or a materially different construction (e.g., LUT-layout/bit-packing transformation, 2-lane + speculative hybrid, or direct-build reduction).

---

## 4. Measurement Method & Frozen Decision Rules

- **Builds:** `BASE` (`opt-level=3, lto=fat, codegen-units=1`) and `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`).
- **Timing:** Paired alternating rounds (`n = 11` for scan arms, `n = 7` for full x4 / end-to-end), `CLOCK_THREAD_CPUTIME_ID` (single-thread scan/decode) and `CLOCK_PROCESS_CPUTIME_ID` + wall clock (multi-thread), both `warm` and `cold32m`, reporting median ms, median paired ratio `arm / S0_stock`, exact binomial 95% CI, wins/n, and `VmHWM` peak RSS.
- **Dissection:** Sub-stage breakdown (`header_sel`, `code_lens`, `build_lut`, `decode_run`) + deterministic Valgrind Callgrind (`Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `Bc`, `Bcm`) + `objdump -dC`.

### Frozen Decision Rules
- **Rule 0 (Mandatory):** Any exactness, `bit_pos`, SHA-256, or malformed `ErrorKind` failure = **FAIL** (fix before any timing).
- **Rule 1 (Per-Core Paid Scan Gate — Held-Out Confirmation):**
  - **STRONG WIN / ADVANCE:** Held-out `wikidata` (`blocks[215..431]`) paid scan CPU `<= 0.900x` `S0_stock` (disjoint 95% CI, both `BASE` and `JCC-32B`), with `text` `<= 0.950x` and no guard corpus (`records`, `random`, `runs`, `pattern`) regressing `> 1.020x`.
  - **PARTIAL / USEFUL MECHANISM:** Held-out `wikidata` paid scan CPU `<= 0.950x` (or decisive `<= 0.850x` on uniform `!multi` guard corpora `records`/`random` with `<= 1.000x` on `wikidata` and `text`, both `BASE` and `JCC-32B`).
  - **SCOPED STOP:** Neither threshold met after Attempt 1 + any justified frozen Attempt 2 rescue; record exact Callgrind/objdump root cause and leave a clean negative verdict with zero workstation spend.
