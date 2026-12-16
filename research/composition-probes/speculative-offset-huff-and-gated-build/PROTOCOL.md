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

---

## 5. Append-Only Attempt 1 Dissection & Attempt 2 Rescue Registration (Frozen Before Attempt 2 Timing)

### 5.1 Attempt 1 Results & Root-Cause Attribution (pin `3e3a29105`)
- **Rule 0:** PASS (`3,430` block-arm checks, `335,329,624` symbols, `209,700,196` decoded Wikidata bytes with CRC exact, `10/10` malformed fixtures exact, `0 vzeroupper`).
- **Measured Attempt 1 (`n=11` warm, BASE):**
  - `G1_per_group_gate`: neutral (`0.9937x` full `wikidata`, `0.9984x` held-out, `1.0012x` `text`), because `1,273/1,606` active Wikidata tables already have `group_sel >= 128` and `build_lut` is only `~10%` of scan CPU (`14.6 ms` vs `135.7 ms` decode in timed census).
  - `P1`–`P4` (`spec-offset-huff`): lost decisively (`1.68x–2.39x` on `wikidata`/`text`/`records`, `1.18x–2.16x` on `random`).
- **Disassembly & Census Root Cause:**
  1. **`objdump -dC` proved LLVM defeated Attempt 1's speculative loads:** LLVM's `SimplifyCFG`/`Sink` pass sunk `e8, e9, e10` past `if c0 != 0` and converted the branchless `cmov` selector into a **serial branch** on `len0` (`shr $0x2e; jmp ...; shr $0x2c; mov (%rdi,%rsi,4)`), destroying parallelism, adding a ~66%-mispredicted branch on every lookup, and spilling `r.live` to `0x48(%rsp)`.
  2. **Census exposed two huge structural opportunities:**
     - **Opportunity A (`K <= 6` `PDEP`-packed 4 KiB `B=10` LUT):** On `wikidata.bz2`, `29.1%` of lookups hit the stock `K=3` ceiling and `23.3%` consume `<= 6` bits (wasting 4-7 bits of the 10-bit window!). On `text.bz2`, `42.7%` hit `K=3` and `28.4%` consume `<= 6` bits (`19.7%` at `len0 == 6`)! Because `>88%` of short symbols are `< 16` (4 bits) and `~70%` are `< 8` (3 bits), an 8-mask BMI2 `_pdep_u64` layout packs up to **5 symbols `< 16` or 6 symbols `< 8` (plus mixed 3- and 4-symbol `< 256` combinations)** inside the **exact same 4 KiB `u32[1024]` LUT** with zero extra L1d bytes, zero extra branches (1-cache-line `[u64; 8]` mask load + 1 off-chain `pdep` + 1 `u64` store), and a single-pass `O(1024)` LUT-composition builder!
     - **Opportunity B (Adaptive dominant-stride `Fixed7x4`/`Fixed8x4` on `!multi`):** Census revealed `random.bz2` has `93.8%` `len0 == 7` (not 8!), giving an `82.5%` 4-step fixed-7 quad hit rate (`+0,+7,+14,+21`) with zero `cmov`s and zero load-sinking!

### 5.2 Registered Attempt 2 Rescue Arms (Evaluated Under Unchanged Frozen Rules 0 & 1)
- **`R1_pdep_k6_b10`:** Exact 4 KiB `u32[1024]` `B=10` LUT packing up to `K <= 6` symbols via 8-mask branchless BMI2 `_pdep_u64` (built by single-pass LUT self-composition after `K=1..2` fill), stock `!multi` path.
- **`R2_pdep_k6_b10_quad`:** `R1_pdep_k6_b10` + adaptive dominant-stride `!multi` 4-step speculative quad chain (`Fixed7x4` when `counts[7]` dominates, `Fixed8x4` when `counts[8]` dominates, else stock `5`-step).
- **`R3_pdep_k6_b11_adapt`:** Adaptive `B=11` (`8 KiB/table`) `PDEP-K6` LUT when a block's active tables fit in `<= 32 KiB` L1d (`n_active <= 4` and `group_sel >= 128`), falling back to `B=10` `PDEP-K6` (`4 KiB`) on 5-6 table blocks (`text`), plus adaptive `!multi` quad chain.
- **`R4_true_spec_quad_only`:** Clean zero-spill `#[inline(never)]` BMI2 leaf isolating true non-sunk speculative execution (4-step `Fixed7x4`/`Fixed8x4` on `!multi` + bitwise non-sinkable 2-step `{8,9,10}` on `multi`) to cleanly separate Attempt 1's codegen bug from the underlying speculative-load mechanism.

---

## 6. Append-Only Attempt 2 Dissection & Attempt 3 Registration (Frozen Before Attempt 3 Timing)

### 6.1 Attempt 2 Results & Root-Cause Attribution
- **Rule 0:** PASS (`1,470` block-arm checks, `143,712,696` symbols, `209,700,196` decoded Wikidata bytes + CRC exact, `10/10` malformed fixtures exact).
- **Measured Attempt 2 (`n=11` warm, BASE):**
  - **`random.bz2`:** `R2_pdep_k6_b10_quad` (`Fixed7x4`) won **`0.8758x` [0.8651, 0.8966] (11/11 wins, -12.4%)**; `R1` (`Stock5` in a dedicated `#[inline(never)]` BMI2 leaf) won **`0.9163x` (11/11 wins, -8.4%)**.
  - **`records.bz2`:** `R1` (`Stock5` clean BMI2 leaf) won **`0.9252x` [0.9168, 0.9359] (11/11 wins, -7.5%)**, while `Fixed8x4` lost (`1.137x`) because `records` has only `61.4%` `len0==8` (`23%` quad hit rate). Raising the `Fixed7x4`/`Fixed8x4` Kraft threshold to `>= 900/1024` preserves both wins cleanly.
  - **`wikidata` & `text` (`PDEP-K6`):** Lost (`1.289x` wikidata, `1.193x` text) for three exact measured causes: (1) unoptimized `K<=6` table builder added `+12 ms` (`22.84` vs `10.90 ms`), (2) `B=10` `K<=6` only reduced lookups by `-4.1%` on Wikidata (`2.133 -> 2.217` sym/lookup in batch; `K=3` already captures `95.9%` of the 10-bit window), and (3) `MOST=24` forced `~40%` of every 50-symbol selector run out of the batch loop into the ununrolled tail.
- **Disassembly Discovery in Production `S0_stock` (`decode_runs_bmi2_stock`):**
  `objdump -dC` of production `S0_stock` revealed `~70` instructions per 4-step batch and `619` `%rsp` stack references: (a) `12` instructions/batch of per-step `and $0xf; sub %eax, %ebx` to maintain `r.live`, (b) `17` instructions/refill (`cmp -9`, `cmp data_len`, `movbe`, `shrx`, `or`, `(63-live)>>3`, `pos += take`, `live += take*8`), (c) per-batch `&mut chunk[ck..ck+20]` bounds check (`cmp $0x413`), (d) stack spill `mov 0xc8(%rsp), %r13` inside the hot loop, and (e) legacy `1 KiB` `chunk` staging + `Patches::flush` double-writing all 25 MB of `SymBuf.bytes` (`#3399` removed `u8->u16` widening, making `chunk` staging obsolete!).

### 6.2 Registered Attempt 3 Arms (Evaluated Under Unchanged Frozen Rules 0 & 1)
All arms use `#![forbid(unsafe_code)]` decoder core (BMI2 leaf dispatch under `#![deny(unsafe_op_in_unsafe_fn)]`), exact `B=10, K<=3` canonical `Huff` tables (`4 KiB/table`), and direct writes into `SymBuf.bytes`:
- **`D1_bitpos_direct`:** Replaces `(pos, live)` + `Reg::refill` + `1 KiB chunk` + `Patches::flush` with:
  1. **Direct `SymBuf.bytes` write** (zero `chunk` staging, zero `Patches::flush` copy, zero `ck & 15`, inline `pos256.push` on cold `SYM256`);
  2. **Single-register `bit_pos` pipelined refill**: exploits `e & 0x30 == 0` so `(e0.wrapping_add(e1).wrapping_add(e2)) & 63 == len0 + len1 + len2` with zero per-step `and/sub`, reloading `v = u64::from_be_bytes(data[bp3>>3..]) << (bp3 & 7)` in parallel under step 3's `lut` load (`>= 57` live bits, leaving `>= 47` after step 3; zero `live` register, zero `pos` register, zero `take`/`or`);
  3. **Zero-spill `#[inline(never)]` BMI2 leaf** functions (`multi` 4-step and `!multi` 5-step).
- **`D2_bitpos_direct_quad`:** `D1_bitpos_direct` + Kraft-gated (`>= 900/1024`) `Fixed7x4`/`Fixed8x4` speculative 4-step quad chain on `!multi` tables (`random` 93.8% `len0==7`, leaving `records` on `D1`'s fast 5-step leaf).
- **`D3_bitpos_direct_gated`:** `D2_bitpos_direct_quad` + per-group selector-usage-gated `Huff::build_into` (`group_sel[g]` gating `K=2`, `K=3`, `SubLut`).
- **`D4_bitpos_2lane_paid`:** Composes `D2_bitpos_direct_quad`'s ultra-lean 2-GPR-per-lane `bit_pos` engine with 2-lane inter-block execution + AVX2 5-nibble stride-2 block discovery + exact bit-chain reconciliation (and end-to-end whole-decoder comparison through `mibz2::decode_block` on `wikidata` x1/x4 and guards).

---

## 7. Append-Only Attempt 3 Dissection & Attempt 4 Registration (Frozen Before Attempt 4 Timing)

### 7.1 Attempt 3 Results & Disassembly Root-Cause Attribution
- **Rule 0:** PASS (`1,960` block-arm checks, `191,616,928` symbols, `209,700,196` decoded Wikidata bytes + CRC exact, `10/10` malformed fixtures exact).
- **Measured Attempt 3 (`n=11` warm, `BASE`):**
  - `D2_bitpos4_quad` / `D4_bitpos3_quad`: `random` won **`0.8387x` [0.7999, 0.8483] (11/11 wins, -16.1%, `-6.27 ms`)**, `records` won **`0.9658x` (11/11 wins)**, `pattern` won **`0.9683x` (10/11 wins)**; `wikidata` lost (`1.053–1.061x`) because `reload_be64` every 3–4 steps adds `bswap+shlx` and `bp` latency vs `Reg::refill`.
  - `D5_reg_direct_quad` / `D6_reg_direct_gated` (`Reg::refill` + batched `live` subtract + direct `SymBuf.bytes` write + Kraft-gated `Fixed7x4`/`Fixed8x4`):
    - `wikidata_all`: **`0.9994x`** (`64.960` vs `65.106 ms`), `wikidata_heldout`: `1.0026x` (`32.557` vs `32.542 ms`) — neutral despite per-run `#[inline(never)]` leaf call overhead;
    - `random`: **`0.8371x` (-16.3%, `-6.17 ms`)**; `records`: `0.9875–0.9952x` (due to `Reg <-> bit_pos` conversion per selector run instead of staying in `Reg` 5-step); `pattern`: **`0.9659x` (11/11 wins)**.
- **Disassembly & `#3196` Callgrind Synthesis:**
  Inspecting `#3196`'s `span_2lane_*` alongside our `RegDirect` assembly exposed why `#3196`'s `s2_b10_2l` / `m8_regime_2l` incurred `+14.3% Ir`, `+56% Dr` (`+15.7M` reads), and `+53% Dw` (`+8.6M` writes) vs `s1_u8` while STILL beating `s1_u8` by `-9%..-11%`:
  1. Legacy `1 KiB` `chunk` staging + `flush_lane_cold` + `cka & CHUNK_MASK` double-wrote every symbol;
  2. Per-step `ra.skip_short_shl_low4` / `rb.skip_short_shl_low4` spent `16` instructions per 2-lane batch on `and $15; sub live`;
  3. Per-run `(inner_limit - pos) / 3` division and 11-argument leaf calls fired twice as often as single-lane (every ~25 symbols);
  4. On `!multi` (`records`, `random`), `#3196` emitted 10 separate masked byte stores per batch with zero `u32` packing and zero `Fixed7x4`/`Fixed8x4` quad speculation.

### 7.2 Registered Attempt 4 Arms (Evaluated Under Unchanged Frozen Rules 0 & 1)
All arms preserve `#![forbid(unsafe_code)]` core (only `#[target_feature(enable = "bmi2")]` / `avx2` safe leaf wrappers under `#![deny(unsafe_op_in_unsafe_fn)]`), emit directly into compact `u8` `SymBuf`, and reuse `#3196`'s verified `F_avx2_5n_64b` discovery + exact bit-chain reconciliation for paid 2-lane arms:
- **`D7_direct_1lane`:** Single-lane block-scoped BMI2 direct-write engine (ZERO per-run call overhead, ZERO `chunk`/`Patches::flush`, batched `live -= (e0+e1+e2) & 63` on 4-step `multi`, batched `live -= (e0+e1+e2+e3) & 63` + `u32`+`u8` direct write on 5-step `!multi`, and Kraft-gated `>= 900/1024` `Fixed7x4`/`Fixed8x4` quad chain on `!multi`).
- **`D8_direct_2lane_unpaid`:** Direct-write batched-`live` Regime-Aware 2-lane engine (`B=10` `multi` / `B=9` `!multi` when `n_active >= 4`, zero `chunk`/`Patches::flush`, zero `/3` division, batched `live` in both lanes, packed `u32`+`u8` store on `!multi`) with pre-known block offsets (isolates pure A2+A3 gain).
- **`D9_direct_2lane_paid`:** `D8_direct_2lane_unpaid` **fully paid** with inline `F_avx2_5n_64b` discovery + exact bit-chain reconciliation + exact serial malformed-input fallback.
- **`D10_direct_2lane_quad_paid`:** `D9_direct_2lane_paid` + independent per-lane Kraft-gated (`>= 900/1024`) `Fixed7x4`/`Fixed8x4` 2-lane speculative quad chain on `!multi` tables (`8` parallel lookups / batch on `random`), plus full end-to-end whole-decoder comparison through `mibz2::decode_block::<OpenCells>` on `wikidata` (`x1` and `x4`) and guard corpora (1T and 2T).

### 7.3 Attempt 4 Disassembly Discovery & Final Confirmation Freeze (Before Final Confirmation Matrix)
- **Disassembly discovery on initial Attempt 4:** Passing fat slices `&mut [u8]` + batched-`live` registers to 2-lane BMI2 leaves emitted `6` `panic_bounds_check` calls and `80` `%rsp` stack spills (`1.24x` on `wikidata`). Replacing `&mut [u8]` with a **fixed-size `&mut [u8; 4112]` (`WIN_LEN = 4096 + 16`) direct window** into `SymBuf.bytes[out..out+4112]` indexed by `o & 4095` eliminates ALL inner bounds checks (`0 calls`), ALL hot-loop spills (`36` prologue/epilogue `%rsp` refs), AND ALL `chunk` staging / `Patches::flush` double-writes — cutting `D7_direct_1lane` on `random` to **`0.7564x`–`0.8051x` (`-19.5%..-24.4%`, 11/11 wins)** and `records` to **`0.9239x`–`0.9337x` (`-6.6%..-7.6%`, 11/11 wins)**, while `D8`/`D9` 2-lane hit `0.865x`/`0.907x` on `records` and `0.818x`/`0.852x` on `random`.
- **Final confirmation arm (`D11_adaptive_1lane` & `D11g_adaptive_1lane_g`):** Selector-share regime dispatch (`single_sel * 2 >= total_sel`, zero extra pass, computed from `group_sel[g]`) selects `WIN_LEN` direct-window + Kraft-gated (`>= 900/1024`) `Fixed7x4`/`Fixed8x4` + `single5` on `!multi`-dominated blocks (`records`, `random`, `pattern`) and block-scoped `S0_stock` `multi` on `multi`-dominated blocks (`wikidata`, `text`), with `D11g` adding per-group `group_sel[g]` table-build gating (`pair >= 16, triple >= 128, sublut >= 4`).
- **Final confirmation protocol (frozen before `release-fat` `BASE` + `JCC-32B` confirmation runs):**
  - Exactness (Rule 0) on BOTH `BASE` and `JCC-32B` (`release-fat` LTO) binaries;
  - `n = 11` paired alternating rounds warm + `cold32m` on `wikidata_heldout`, `wikidata_all`, `text`, `records`, `random`, `runs`, `pattern` for BOTH `BASE` and `JCC-32B`;
  - Full paid end-to-end decompression (`bench-e2e`, `n = 7`) through `mibz2::decode_block::<OpenCells>` + CRC32 + byte-exact verification on `wikidata`, `text`, `records`, `random`;
  - Deterministic Valgrind Callgrind (`--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=20971520,20,64`) + `objdump -dC` audit (`0` non-finder `vzeroupper`).



## 8. Attempt 5 · overlapping suffixes · 16 December recovery, before census

This extends the speculative-offset mechanism on multi tables only. The
decisions and measurements in sections 1–7 stand at their original pins.
The comparison here is against the current 0.5.31 source at
`36f630fede3cc69cb7c5995becd1f69a59a372b8`, including compact scanning,
OSF and contiguous placement. D11g already falls back to a stock multi
decoder on Wikidata. Its separate uniform-block win motivates no new
work on random data.

**Prediction.** A 10-bit root's shift names a boundary inside an 8-bit
window that we can read at the same time. Price one fixed second load,
regardless of how many boundaries are possible. This avoids P1's four
speculative data loads, branches on guessing right, a second dependent
table lookup to recover symbols, and a 15-bit root. A second read at a
known offset adds bandwidth, a variable shift and a store. In return it
could remove about one in five trips through the Huffman dependency
chain. That is a possible tens-of-core-ms saving on x4 before paying the
join, with no assumed wall conversion. The scanner is only part of total
work.

**Oracle first.** Use the actual sequence of root lengths and symbols on
Wikidata x1 blocks [0,215). For a triple-enabled multi table, simulate
three joint steps when at least twelve symbols remain in the selector run,
then the unchanged tail. The first step reads the production root.
Given its end at depth d in 7..10, admit one ordinary successor of rank
below 16 if it ends at or before 15. A miss costs a full joint step.
Count EOB, short tails, long codes, misses and ineligible groups as paid.
Only if this removes at least 15% of serial lookup steps against stock
on that development prefix does a constructor earn implementation.
Also count the upper limit with arbitrary complete successors through
bit 15. A failure of the narrow test permits one different representation
only if the upper limit clears the same gate. Freeze any such change
before its kernel and timings.

**Construction if earned.** At offset 7 a byte names four possible suffix
actions. Each 11-bit field carries the absolute shift in its low six bits,
an extra count and a four-bit symbol. The 20 remaining bits can overlap
six identity fields for short advances. The left root names the field to
shift out, including identities. Budget 2 KiB/table plus the root, no
per-stream persistent cache. Preserve all original special, refill,
selector-tail, scratch reuse and error behaviour. No cross-copy reuse.

**Rules for this new screen.** Freeze one build per arm before held-out
timings. Rule 0 applies before timing. Compare exact compact bytes,
patches, endpoints, CRC-checked output and malformed errors against the
pin, including guards from section 2, x1 and concatenated x4. Include
synthetic codebooks and bad streams. Use Linux CPU, wall, fault and RSS
observations, matched optimized fat-LTO single-CGU builds and alternating
orders on this shared VM. Inspect emitted assembly. No Valgrind is
installed here. For the new development screen use 11 warm pairs of
single-thread paid scans including header and construction. Regardless
of direction run a diagnostic of 7 paired full x4 `decode_parallel`
calls, 10 requested threads with identical service-target topology for
the shipped direct path. Report medians, paired signed wins and a
conservative distribution-free median interval. No claim of i9 transfer.
A loss on development is a stop for this representation, with disjoint
[215,431) predictions and observations reported as a check. A possible
win needs the original Rule 1 held-out and guard matrix on both layouts,
plus an x4 API improvement with its interval below parity to advance.
Only a distinct new cost-removal argument earns one predeclared rescue,
never repeated tuning. Stop on a decisive obstruction or budget cap.

**Bound.** Recovery consumes at most 1,000 additional CPU seconds for
local builds, fixtures and experiments combined, counting 25 s for the
initial check and measuring child CPU thereafter. This fits inside 90
active minutes if the whole earlier 71m31s lease interval is reserved.
The custody limit is earlier than 15:55 UTC. No queue, workstation,
production, root default or release edits. Evidence remains local VM
research only.

### 8.1 Conditional rescue before any paid timings

The generated join loop contains 95 straight-line instructions for
three steps, against 80 for four steps in stock. The two hot paths each
have three stack references. A second variable-position store, a
variable shift and more frequent refills would erase the development
depth saving if instruction throughput dominated. If the new scan
loses, test one representation that eliminates that second store **and**
the variable shift selecting the suffix action.

The proposed join adds a prepacked correction to the stock command.
A correction supplies at most 3−c further ordinary bytes, an increment
to the count and the difference in length, where c is the left command's
count. Those fields fit in the free symbol slots, count and low nibble.
Use one 10-bit right key, bits [0,2) and [7,15). The overlap partitions
the 1,024 roots into 32 classes. For each class choose the pair (c,d)
with the greatest number of left slots among c in 1..2 and d in 7..10,
breaking ties by smaller c then smaller d. This admits a single common
correction per right key and completely determines membership at build
time from the left table. Every other left slot costs a step too.

Run the oracle first on development only with membership and output
correction supplied, a three-step batch of at most nine symbols and the
same gating and tail rules. Count a second, less constrained diagnostic
where each left root may use its own exact correction for free. Require
at least the original 15% depth saving on the realizable class rule
before writing a constructor. Otherwise stop here. An earned build
retains the same exactness and price tests as section 8. No other rescue,
new mechanism or extension to the compute budget.
