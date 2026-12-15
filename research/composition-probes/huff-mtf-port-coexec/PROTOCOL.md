# Protocol: Port-Complementary Co-Execution of Canonical Huffman Acquisition and AVX2 MTF/RLE2 (`huff-mtf-port-coexec`)

- **Investigation:** `decoder-composition--huff-mtf-port-coexec`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanism:** `port-complementary-huff-mtf-coexec`
- **Base pin (`origin/master`):** `b3770017298f3418def43242cd04c4d6223c5206` (includes production `u8` symbol handover `#3399`, `OpenCells` + `OSF`, and `src/pooled.rs` `PSHL`)
- **Host / toolchain (local VM diagnostic, NOT physical i9-10900K):** 2-vCPU Intel Xeon @ 2.30 GHz (Haswell-EP class, 32 KiB L1d, 256 KiB L2, 45 MiB L3, AVX2, BMI1, BMI2, LZCNT, POPCNT), Linux x86_64, `rustc 1.100.0`, `valgrind --tool=callgrind`, `objdump`.
- **Budget & scope:** <= 1.5 active hours on local VM compute; zero edits to repository `src/`, `Cargo.toml`, or `bench/workstation-queue.txt`; zero workstation queue spend.

---

## 1. Question & Microarchitectural Hypothesis

Prior investigations established two hard walls in `mibz2`'s front end (`scan + front`, ~`765–780 M Ir` and ~`137–142 ms` CPU on pinned `wikidata.bz2` on one VM core):

1. **Sequential micro-chunking (`#3197` `F1`) does not overlap execution ports:** Decoding 1,024 symbols in `Huff::decode_run` (~255 M Ir, ~61–73 ms) and then draining 1,024 symbols in `runs::front_avx2` (~385 M Ir, ~62–64 ms) cuts `D1mr`/`DLmw` by `-55%..-66%` yet ties CPU (`1.002×` on `wikidata`) because the two loops run serially, 50× wider than the 192/224-entry OoO ROB.
2. **Same-stage 2-lane interleaving (`#3196`, `#3198`) hits the 32 KiB L1d wall and safe-Rust spill wall:** Interleaving two blocks' 6-table `B=10` Huffman LUTs needs `2 × 6 × 4 KiB = 48 KiB > 32 KiB L1d` (limiting 6-table `text` to `0.97–0.99×`), while safe-Rust 2-lane adds `+14.3% Ir` and `+56% Dr` (yet still won `-12.0%` on `wikidata` and `-24%` on `random` by hiding the 5-cycle `lut[idx] -> shlx` load-to-use latency chain). Meanwhile, `#3195` proved `runs::front_avx2` (`STEPS32`) is Port-5 shuffle-throughput bound (`4 vpshufb` per literal = 4 Port-5 uops/lit).

**Hypothesis (`port-complementary-huff-mtf-coexec`):**
Canonical `B=10` Huffman decoding and branchless `STEPS32` MTF/RLE2 are **almost perfectly complementary across hardware execution ports, register files, and L1d footprint**:
- `Huff::decode_run`: **GPRs + Port 0/6 (`shlx`/`shrx`) + 5-cycle L1d load-to-use latency**, **0 Port-5 uops**, `<= 24 KiB` L1d (1 block's 6 tables).
- `STEPS32` MTF: **XMMs (`f0, f1`) + Port 5 (`4 vpshufb`) + Port 0/1 (`2 vpor`)**, **`3.22 KiB` L1d** (`STEPS` 2 KiB + `cnt[256]` 1 KiB + `tail[224]` 0.22 KiB).
- **Combined L1d footprint = `<= 27.5 KiB <= 32 KiB L1d`**, even on 6-table `wikidata` and `text`!
- **Combined work balance on `wikidata.bz2`:** ~12.0M Huffman lookups (~61 ms) vs ~15.1M MTF literals (~63 ms) — nearly **1 : 1.25**!

Interleaving `Huff` lookups directly with `STEPS32` MTF literals **inside the same zero-call, zero-`vzeroupper`, zero-spill AVX2+BMI2 inner loop** should allow the CPU's Out-of-Order engine to execute Huffman's 5-cycle L1d load-to-use chain in parallel with MTF's Port-5 `vpshufb` chain, targeting **double-digit paid `scan + front` CPU reductions** and measurable end-to-end whole-decoder gains (`seq` and `pooled.rs` `PSHL`), without exceeding 32 KiB L1d or introducing unpredictable branches.

---

## 2. Exactness, Malformed-Input & B5 Safety Contract (Rule 0 — Mandatory)

Every arm MUST pass 100% before any timing is accepted:
1. **Stage exactness:** Bit-for-bit identical `Runs` (`runs: Vec<u16>`, `counts: [u32; 256]`, `len`) on every `takes_runs` block and identical `ll: Vec<u8>` on every Column block against shipped `origin/master` (`read_item_compact` + `runs::front_compact` / `mtf::mtf_compact`) across all 6 corpora:
   - `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, `209,700,196 B`)
   - `wikidata_x4.bz2` (4× concatenation, 1,724 blocks, `838,800,784 B`)
   - `text.bz2`, `runs.bz2`, `records.bz2`, `random.bz2`, `multistream.bz2`
2. **Whole-decode byte & CRC exactness:** Full decoded output SHA-256 and 8-byte wrapping fold byte-identical to `mibz2::decode` and Python `bz2.decompress` on all corpora (`seq` and `pool`).
3. **Synthetic & malformed-input parity:** Exact `Ok` / `ErrorKind` parity on: `Empty`, `NotBz2`, `BadBlockMagic`, `Randomised`, `Truncated` (mid-header, mid-payload, mid-trailer), `BadOrigPtr`, `BadGroups`, `BadSelectors`, `BadSelector`, `BadCodeLength`, `BadHuffmanCode`, `SelectorOverrun`, `RunTooLong` (intra-chunk & cross-chunk), `BlockTooLong`, `BlockCrc`, `StreamCrc`, plus synthetic `sym == 256` (`alpha == 258`), opening-run-only, long-run (`> 127`), and single-byte blocks.
4. **B5 safety & codegen audit (`objdump -dC`):** Every `unsafe` block documents exact pointer/slice bounds and feature preconditions; `0` `vzeroupper` inside any hot co-execution loop; verify register spills (`(%rsp)` refs in hot loop).

---

## 3. Planned Arms (Frozen Before Implementation & Data)

All arms live in an isolated overlay compiled with `rustc --edition=2021 -Copt-level=3 -Ccodegen-units=1 -Clto=fat` against exact `origin/master` `src/` (both `default` and `JCC-32B` builds: `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`).

### Stage Arms (`scan + front` → `Runs` / `ll`, charging header parse + table build + Huff + RLE2 + MTF)
- **`C0_prod_u8` (Production Control):** Exact shipped `origin/master` `read_item_compact` (`u8` `SymBuf`) + `runs::front_compact` / `mtf::mtf_compact`.
- **`F1_seq_chunk` (Non-Interleaved L1d Micro-Chunk Ablation):** Zero-`SymBuf` 1 KiB L1d staging buffer executing `Huff` then `MTF` serially per chunk (reproduces `#3197 F1`'s cache-only baseline on post-`#3399` master to cleanly separate cache savings from true port-complementary OoO co-execution).
- **`A1_ring_coexec` (Intra-Block Ring Port-Complementary Co-Execution):** Single-block 256 B (4 × 64 B) L1d-hot ring + 4-word `lit`/`one` bitmaps (`0.31 KiB` total); `Huff` stays 1–2 slots ahead of `MTF`, executing **interleaved `Huff` lookup(s) + `STEPS32` MTF literal(s)** inside ONE zero-call, zero-`vzeroupper` AVX2+BMI2 inner loop. Zero `SymBuf`, zero heap bitmaps, `<= 27.5 KiB <= 32 KiB L1d`. Dynamic Column bailout on `!takes_runs` blocks (exact fallback to `mtf_compact`).
- **`A2_interblock_coexec` (Inter-Block Lockstep Co-Execution `Huff(B) + MTF(A)`):** Pipelined across consecutive blocks (`Huff(B)` into `SymBuf_B` interleaved strictly inside one AVX2+BMI2 inner loop with `MTF(A)` from `SymBuf_A`), zero intra-block ring refill coupling, zero dynamic `takes_runs` ambiguity, `<= 27.5 KiB <= 32 KiB L1d`.
- **`A3_raw2l_huff` (Ablation: Raw-Pointer Zero-Spill 2-Lane Interleaved BMI2 Huffman + `front_compact`):** Unchecked raw-pointer 2-lane Huffman (`u8` `SymBuf`) eliminating `#3196/#3198`'s safe-Rust spill tax, establishing whether cross-stage port complementarity (`A1`/`A2`, `<= 27.5 KiB`) beats same-stage 2-lane (`A3`, `48 KiB`) on 6-table `wikidata` and `text`.

### Whole-Decoder End-to-End Arms (`OpenCells` + RLE1 + CRC)
- **`SEQ_C0` vs `SEQ_BEST`:** Sequential whole-stream decode on `wikidata` (×1), `text`, `runs`, `records`, `random`, `multistream`.
- **`POOL_C0` vs `POOL_BEST`:** Equal-core whole-block pool (`src/pooled.rs` `PSHL`) at `W = 1, 2` on `wikidata_x4` (838.8 MB) and guards, charging block discovery, header/table build, entropy+MTF, `OpenCells`, RLE1, CRC, ordered consumption, and peak RSS (`VmHWM`).

---

## 4. Measurement Protocol & Frozen Decision Rules

- **Metrics:** Post-join `CLOCK_PROCESS_CPUTIME_ID` (nanosecond resolution, immune to `#3151` staleness) for CPU, `CLOCK_MONOTONIC` for wall, `/proc/self/status` `VmHWM` for peak RSS, plus deterministic Valgrind Callgrind (`--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=20971520,20,64`) for `Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`.
- **Paired alternating rounds:** `n = 9` for primary stage (`wikidata`, `text`) in BOTH `default` and `JCC-32B` builds (`warm` and `cold64`), `n = 7` for guards and `seq`, `n = 5` for `pool x4`. Report medians, exact paired ratio medians, bootstrap/order-stat intervals, and win counts.
- **Frozen Decision Rules:**
  - **Rule 0 (Mandatory):** Any exactness, CRC, malformed-input, or `vzeroupper` audit failure is `FAIL / VOID` until fixed.
  - **Rule 1 (Primary Stage Breakthrough Gate):** `PASS` if the winning co-execution arm achieves **paid `scan + front` CPU `<= 0.880×` vs `C0_prod_u8` (`>= 12%` reduction)** on `wikidata.bz2` AND **`<= 0.900×` on 6-table `text.bz2`** in BOTH `default` and `JCC-32B` builds (`>= 8/9` paired wins), with no guard corpus (`runs`, `records`, `random`, `multistream`) regressing `> 1.020×`.
  - **Rule 2 (End-to-End Composition Gate):** `PASS` if the winning arm improves whole-decode paid CPU by `>= 2.0%` on `wikidata_x4` (`seq` and `pool` `W=1,2`) with peak RSS `<= 1.01×` `C0` and zero guard regressions `> 1.020×`.
  - **Diagnostic Rescue Clause:** If Attempt 1 misses Rule 1/2 due to an identifiable, attributable codegen or scheduling defect (e.g., register spills, unroll/co-ratio mismatch, `vpshufb` memory-operand folding, `FoldSink` / `A2` coupling), log the exact diagnosis from `objdump`/Callgrind and freeze **Attempt 2 Rescue** before timing it under the same unchanged rules. Otherwise record an honest `PARTIAL` or `SCOPED STOP` with exact attribution.

---

## 5. Append-Only Diagnostic Rescue Log (Frozen Before Confirmation Measurements)

### Attempt 1 Diagnosis (`coexec_leaf_*` called per 64-symbol chunk with 14 `&mut` args & 5-way `CoExit`)
- Pilot on `text.bz2` / `wikidata.bz2` lost (`A1` 165.8 ms, `A2` 157.5 ms vs `C0` 123 ms on `wikidata`).
- **Callgrind + `objdump` attribution:**
  1. L1d working-set hypothesis confirmed: 16×64 B intra-block ring (`A1`, `<= 28.5 KiB`) reduced 6-table `text.bz2` `D1mr` by `-47.6%` (`620.3k -> 325.0k`) and `D1mw` by `-40.2%` (`474.1k -> 283.6k`), whereas 2-block `A3` (`48 KiB`) increased `D1mr` by `+68.6%` (`1,045.7k`).
  2. Calling `#[inline(never)]` per 64-symbol chunk with a 5-way `CoExit` enum produced **324,086 `Bim`** (`A2`) and **187,330 `Bim`** (`A1`) vs `371 Bim` (`C0`), plus `+105M` stack spills across the 14-arg boundary.

### Attempt 2 Diagnosis (Inlined loop with `#[cold]` calls inside hot loop)
- Inlining eliminated `Bim` (`324,086 -> 374`), **but** leaving `#[cold]` function calls (`decode_entry_slow`, `second_avx2_cold`) inside the combined loop triggered a catastrophic System V ABI spill: System V x86-64 ABI has **0 callee-saved XMM registers and only 6 callee-saved GPRs**. Because combined `Huff + MTF` holds `f0`/`f1` (2 XMMs) + 12 GPRs live, LLVM spilled `f0`/`f1` (**14.0M XMM stack writes in `sse2.rs`**) and 6+ GPRs (`+114M D refs`, `453.2M` vs `346.5M Ir`).

### Attempt 3 Rescue — Frozen Candidate Architecture (`coexec_a2_leaf_v3`, `coexec_a1_leaf_v3`, `raw_2lane_leaf_v3`, `decode_seq_arm(A2)`, `decode_pool_a2`)
Four orthogonal, `objdump`/Callgrind-attributed fixes applied together before frozen confirmation:
1. **Strictly Zero-Call Single-Struct Leaves:** Every hot leaf takes a single `&mut State` pointer (`1 GPR`) and executes `STEPS32`, `runs::second` (inline), `w == 0` word advance, `long_inline`, and (in `A1`) `bitmap64_u8` commits with **zero `call` instructions** inside the leaf, freeing all 15 GPRs and all 16 XMM registers (0 XMM spills, 0 indirect jump tables).
2. **Compact 1× DSB-Resident Loop + Single-Pointer Refill (`src = data + pos`, `h_limit`):** Shrunk `coexec_a2_leaf_v3` from 6 KiB (4× unroll blowing Haswell's 1,536-uop DSB) to ~420 instructions with 1 copy of `STEPS32`/`runs::second`/`w == 0`, period-4 `refill_ctr` at loop bottom (all MTF temps dead), and zero `st.a_done`/`st.a_failed` memory loads on the 94% fast path.
3. **Removed Spurious `!is_multi()` Bailout:** Verified in `src/huff.rs::fill_lut` that non-multi tables (`min_len > 5`) still populate `CNT = 1`, `SYM1 = s`, `BITS <= 10` in `t.lut`; removing `!is_multi()` kept **100%** of `wikidata.bz2` selector runs inside `coexec_a2_leaf_v3` and `raw_2lane_leaf_v3` (fixing the 80% solo-finish bailout observed in Callgrind).
4. **In-Leaf Selector Switching (`coexec_a2_leaf_v3`) + Full-Decode Integration (`seq A2`, `pool_a2`):** Moved `sel_runs_b` iteration and 0..=2 tail-symbol completion directly inside `coexec_a2_leaf_v3` (1 call per block pair instead of ~350k calls/stream, eliminating per-selector-run `vzeroupper` + 5-YMM constant reloads + callee-save push/pop), and wired exact whole-decode `decode_seq_arm(A2)` and deadlock-free `PSHL` `decode_pool_a2` (`OpenCells` + RLE1 + CRC32).

All frozen Rule 0, Rule 1, and Rule 2 confirmation suites (`default` and `JCC-32B`, `warm` and `cold64`, Callgrind, `seq`, and `pool W=1,2`) run on this exact committed pin with zero further code changes.

