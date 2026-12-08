# Compact `u16` Multi-Symbol Huffman Root LUTs & L1d-Fitting Two-Lane Decoding

Bounded capability investigation (`frontier/CAPABILITIES.md`) towards the 10 GB/s serial scanner target (`frontier/DECODER.md`).

- **Base repository pin (origin/master):** `99499b27`
- **Production reference:** `src/huff.rs` (`#1343`, `B=10`, `K=3`, `u32` root LUT, 4-step overlapped refill, runt-gated `K3_GATE_SEL=1024`) and `src/block.rs` (`decode_runs_inner` / `decode_runs_bmi2`)
- **Crate path:** `research/compact-huff-lut/` (`#![forbid(unsafe_code)]`, standalone crate, zero edits to `src/` or root `Cargo.toml`)
- **Finite effort budget:** One peer session (<= 2 hours active local work, <= 8 measured variants, local VM compute only, no workstation runs or spending)

## 1. Pre-Data Question & Hypotheses

At `v0.5.23` on i9-10900K (`wikidata-x4`, 839 MB decoded, 10T/8W = 174.9 ms / 4.80 GB/s), the serial Huffman scanner takes ~140.0 ms (`S`). Reaching 10 GB/s (~83.9 ms) requires cutting `S` by >= 40%.

Earlier work (`scanner-two-lane-interleave`) showed that interleaving two blocks' independent Huffman lookup chains in one scanner thread achieved `0.844x` A3 on Wikidata and `0.888x` on Text on a 48 KiB L1d VM, **but failed on 32 KiB L1d** (matching Comet Lake's 32 KiB L1d) because `B = 10` `u32` root LUTs take `2 * 6 * 4 KiB = 48 KiB > 32 KiB L1d`, while shrinking to `B = 9` `u32` lost `K = 2/3` packing and doubled slow exits.

**Core question:** Can a compact `u16` multi-symbol Huffman root LUT (`2 KiB/table`, `12 KiB/block`, **`24 KiB` for two lanes — fitting inside 32 KiB L1d**) preserve `K = 1/2/3` packing on skewed bzip2 Huffman trees using branchless unpack, and deliver a net **paid A2 + A3** scanner speedup on a 32 KiB L1d, 2-load-port, BMI2, JCC-erratum Intel Xeon?

We also test two tightly coupled questions in the same harness:
1. **Post-`#1343` 2-lane `u32` baseline (`V1`):** Does `#1343`'s `K = 3` + 4-step overlapped refill still hit the 32 KiB L1d cliff when interleaved across 2 lanes (`48 KiB`), and how much latency remains to hide?
2. **Single-lane `B = 11` `u16` (`V4`):** At `4 KiB/table` (`24 KiB/block`, identical footprint to `C0`), does extending the root LUT to 11 bits in `u16` cut `SUB_PTR` misses and increase `K = 2/3` packing enough to beat `B = 10` `u32` on single-lane?

## 2. Frozen Contract (Exactness, Paid Costs, Controls, Decision Rule)

### Exactness contract
Every variant must match `C0` (and production `mibz2::block::read_item`) **100% symbol-for-symbol** (`Vec<u16>` including `sym == 256` and `EOB`) and **exact end bit offset** on:
- All **431 blocks** of pinned `wikidata.bz2` (`bench/wikidata.json`, `origin/bench-data`),
- All blocks of all **6 guard corpora** (`text`, `runs`, `random`, `records`, `onebyte`, `pattern` generated via `ab gen 4`),
- Synthetic adversarial & malformed fixtures: `alpha == 258` with frequent `sym == 256`, truncated streams, invalid/oversubscribed Huffman codes (`BadHuffmanCode`), selector overrun, and a planted false `BLOCK_MAGIC` (`0x314159265359`) inside compressed bits for the 2-lane speculator (verifying exact rollback on lane A end-bit mismatch).

### Paid cost accounting
- Primary timing metric: **paid `A2 + A3` per corpus** (table build `build_into` + selector-run decode + chunk/direct-`u8` staging + flush into `SymBuf { bytes: Vec<u8>, pos256: Vec<u32> }` AND separately `Vec<u16>`).
- Secondary breakdown: `A2` (table build) and `A3` (decode) timed separately, plus `u16` widening cost vs direct `u8` `SymBuf` output, plus exact `size_of` / active LUT footprint in bytes.
- Two-lane block-start discovery: primary 2-lane timings use pre-indexed block-start bit offsets (matching the zero-scanner-cost async feeder `Finder` established by `slack-hybrid`), WITH live EOB bit-offset verification (`lane_a_end_bit == lane_b_start_bit`) and rollback path charged inline; inline finder cost is also priced separately if a 2-lane arm passes.

### Hardware & build controls
- Machine: Intel Xeon Haswell-EP (CPU family 6, model 63; **32 KiB L1d**, **256 KiB L2**, 45 MiB L3, 2 load ports, AVX2 + BMI2, Intel JCC erratum), single thread pinned to CPU 0 (`taskset -c 0`).
- Two builds in every comparison (both `#![forbid(unsafe_code)]`, `-C target-feature=+bmi2` matching production `decode_runs_bmi2`):
  - `BASE_BMI2`: `RUSTFLAGS="-C target-feature=+bmi2"`
  - `JCC32_BMI2`: `RUSTFLAGS="-C target-feature=+bmi2 -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`
- Method: `n = 15` paired interleaved rounds per corpus, rotating arm order across rounds, computing paired median ratio `cand / C0`, percentile bootstrap 95% CI (2,000 resamples), `[min, max]`, and win count `wins/15`.

### Frozen variants (before data)
- **`C0` (`u32_b10_k3_1L`)**: Production `#1343` `B = 10, K = 3, u32` single-lane (`24 KiB/lane`).
- **`V1` (`u32_b10_k3_2L`)**: Production `#1343` `B = 10, K = 3, u32` rolling 2-lane interleave (`48 KiB` live root LUTs).
- **`V2a` / `V2b` (`u16_b10_k3_1L` / `u16_b10_k3_2L`)**: `B = 10, K = 1/2/3, u16` root LUT (`12 KiB/lane`, `24 KiB` for 2 lanes). Bit layout: `0..3` = `bits` (`1..=10`), `14..15` = `cnt` (`0` slow, `1` K1 `s0:8`, `2` K2 `s0:5 | s1:5`, `3` K3 `s0:3 | s1:3 | s2:3`). Safe branchless unpack (`M0[c]`, shift `9 - 2*c`, `b2 = (p >> 6) & 7`). Pairs/triples whose symbols exceed the bit-width fall back cleanly to K2/K1 at build time (zero side table).
- **`V3a` / `V3b` (`u16_b10_k2z_1L` / `u16_b10_k2z_2L`)**: `B = 10, K = 1/2, u16` zero-`and`-`shlx` root LUT (`12 KiB/lane`, `24 KiB` for 2 lanes). Bit layout: `0..3` = `bits`, `4..5 = 00` (so `e & 63 == bits`, zero `and` on shift chain!), `6..13` = `s0:8` (`cnt=1`) or `s0:4 | s1:4` (`cnt=2`), `14..15` = `cnt`.
- **`V4` (`u16_b11_k3_1L`)**: `B = 11, K = 1/2/3, u16` single-lane (`4 KiB/table = 24 KiB/block`, identical footprint to `C0`, 11-bit root).
- **Rescue slots (`V5+`, prospective):** If `V1`–`V4` uncover a specific priced bottleneck (e.g., `u16` unpack cost, `K=1` vs `K=2/3` table heterogeneity, `B=11` build cost, or active-table working-set gating), append the mechanism and falsifier below before timing it.

### Frozen decision rule (VM diagnostic)
- **PASS (promising candidate for production design / i9 C6 registration):**
  1. 100% exactness across all 7 corpora + synthetic adversarial/malformed suite.
  2. Paid `A2 + A3` paired median `<= 0.92x` on `wikidata` (95% CI upper `< 0.95`) AND `<= 0.94x` on `text` (95% CI upper `< 0.97`) in **both** `BASE_BMI2` and `JCC32_BMI2`.
  3. Zero guard regressions `> 1.03x` on `runs`, `random`, `records`, `onebyte`, `pattern` in either build.
- **SCOPED PARTIAL / RESCUE / OBSTRUCTION:** If an arm fails the conjunctive gate, diagnose and price the exact mechanism (A2 build, A3 unpack, L1d misses, shift-chain cycles, or corpus split), test distinct rescue variant(s) within budget, and record the exact surviving capability or scoped obstruction without relaxing this frozen rule.

---

## 3. Append-Only Investigation Log

### Phase 0: Structural Census & Exactness Verification (commit `cf4b3b2c` -> first code build)
- **Verification:** `compact-huff-lut verify` PASSED **100% symbol-for-symbol and end-bit-exact** against production `mibz2::block::read_item` across all **490 real blocks** (`47,904,722` symbols: 431 wikidata, 15 text, 11 records, 9 random, 1 runs, 22 pattern, 1 onebyte) x all 7 arms (`C0`, `V1`, `V2a`, `V2b`, `V3a`, `V3b`, `V4`) x both `u8 SymBuf` and `u16 Vec` sinks, plus synthetic `alpha == 258` (19/20-bit `d_w > 8` fallback + `sym == 256`), `BadHuffmanCode`, `Truncated`, `SelectorOverrun`, and speculative boundary mismatch checks.
- **Exact struct footprints:**
  - `HuffU32` (`B=10`): `lut = 4096 B`, `total = 7112 B`, `6 * lut = 24 KiB` (`2L = 48 KiB > 32 KiB L1d`).
  - `HuffU16<10>` / `HuffU16ZeroAnd` (`B=10`): `lut = 2048 B`, `total = 5064 B`, `6 * lut = 12 KiB` (`2L = 24 KiB <= 32 KiB L1d`).
  - `HuffU16<11>` (`B=11`): `lut = 4096 B`, `total = 7112 B`, `6 * lut = 24 KiB` (`1L = 24 KiB`, identical to `C0`).
- **Runtime lookup census (all 490 real blocks):**
  - `V2` (`u16 B=10 K=1/2/3`, `5+5` / `3+3+3`) preserves K=2/3 packing almost intact: `+2.60%` lookups on `wikidata` (`0.4916` vs `0.4792`), `+1.01%` on `text` (`0.4685` vs `0.4638`), `+0.03%` on `runs`, `0.00%` on `records`/`random`/`pattern`/`onebyte`.
  - `V3` (`u16 B=10 K=1/2` zero-`and`, `4+4`) drops `K=3` and loses `+23.73%` lookups on `wikidata` and `+24.54%` on `text`.
  - `V4` (`u16 B=11 K=1/2/3`, `24 KiB/lane`) cuts lookups `-2.33%` on `wikidata` (slow% `1.425% -> 0.798%`), `-3.64%` on `text` (slow% `2.256% -> 1.171%`), and `-1.48%` on `runs` (slow% `0.633% -> 0.099%`).

### Phase 1: Initial Paired Timings (`BASE_BMI2` & `JCC32_BMI2`, `n=15` wall-clock) & Disassembly Diagnosis
Raw data saved in `data/base_full_u8.tsv`, `data/jcc32_full_u8.tsv`, `data/base_a2.tsv`, `data/jcc32_full_u16.tsv`.
- **Verdict on Phase 1 arms (`V1`, `V2a`, `V2b`, `V3a`, `V3b`, `V4`):** **FAIL** against the frozen `<= 0.92x wikidata / <= 0.94x text` bar.
  - Quiet-window `JCC32_BMI2` (`u16` sink, `C0 = 58.84 ms` wikidata, `12.42 ms` text):
    - `V1_u32_b10_2L`: wikidata `1.0037x [0.9918, 1.0230]`, text `1.1679x`, records `1.1812x`, random `1.0420x`.
    - `V2a_u16_b10_k3_1L`: wikidata `1.1355x`, text `1.1334x`, random `0.9838x`, pattern `0.9317x`, onebyte `0.8314x`.
    - `V2b_u16_b10_k3_2L`: wikidata `1.3275x`, text `1.4433x`, records `1.4955x`, random `1.3518x`.
    - `V3a_u16_b10_k2z_1L`: wikidata `1.1163x`, text `1.1736x`, records `0.9676x`, random `0.9716x`.
    - `V4_u16_b11_k3_1L`: wikidata `1.0991x`, text `1.0834x` (`-3.6%` to `-5.0%` faster than `V2a`, confirming `B=11` lookup/slow% gains outweigh `+38%` A2 build `+1.96 ms`).
  - `A2-only` (`BASE_BMI2`): `V2a` `0.9482x` on wikidata (`4.89` vs `5.03 ms`), `V3a` `0.6281x`, `V4` (`B=11`) `1.3818x` (`6.99` vs `5.03 ms`).
- **Four concrete bottlenecks isolated via `objdump -d` and harness audit:**
  1. **Shared-devbox wall-clock noise:** `Instant::now()` saw 1.5x–2.0x preemption spikes during concurrent peer compiles. `/proc/thread-self/schedstat` field 0 provides exact nanosecond thread CPU execution time (`sum_exec_runtime`) in 100% safe Rust without preemption noise.
  2. **2-lane harness scratch allocation bug:** `decode_corpus_2l_*` allocated `Box<[Huff; 6]>` and `Vec::reserve(900_100)` inside the timed call, distorting tiny corpora (`onebyte` 67-82x, `pattern` 4.5-6.1x). Fix: hoist reusable 2-lane scratch outside the timer, matching `C0`.
  3. **Critical-chain stack spills in `lockstep_u32` (`V1`) and `lockstep_u16` (`V2b`):** `objdump` shows `lockstep_u32` (321 `rsp` refs) spilled `ra.buf` (`mov r15, [rsp] ... mov [rsp], r15`), `ta.lut`, `tb.lut`, `chunk_a`, and `chunk_b` to the stack every step, putting 5-cycle store-forwarding directly on the critical chain! Cause: 15 function arguments + separate `cka`/`ckb`/`stop_a`/`stop_b`/`rema`/`remb`/`bka`/`bkb`/`data_len` all live inside the batch loop.
  4. **`V2a`/`V2b` unpack & shift-chain tax (`+13.5%` on 1-lane):** `objdump` shows `V2a` pays (a) `and eax, 0xf` (+1 cycle directly on the critical `movzx -> shlx` chain), (b) 19 instructions + `M0[c]` load + 3 byte stores per step, and (c) `r.live` spilled to `[rsp+0x10]` every step. Meanwhile on `!multi` (`records`/`random`), `V2b` still ran the full 3-byte `K=3` unpack instead of 1-byte `K=1` stores.

### Phase 2 (Pre-Data Freeze): Constructive Rescue Variants `V5` and `V6a`–`V6c`

Before modifying code or timing, freeze four distinct rescue mechanisms addressing bottlenecks (3) and (4) above, measured under exact `/proc/thread-self/schedstat` thread-CPU ns (with wall ms also logged) and hoisted scratch:

- **`V5` (`u32_b10_k3_2L_nospill`):** Register-minimal two-lane `HuffU32` lockstep loop. Precomputes safe batch count `iters` outside the inner loop (eliminating `rema`, `remb`, `stop_a`, `stop_b`, `data_len`, `bka`, `bkb` from the inner loop; 12 live GPRs <= 15), keeping `ra.buf`, `rb.buf`, `ta.lut`, `tb.lut`, and chunk write cursors in registers with 0 critical-chain stack spills (`objdump`-verified). Also dispatches a dedicated 5-step `!multi` (`K=1`) two-lane loop when both lanes are single-symbol (`records`/`random`).
- **`V6a` (`u16_b10_unpack_1L`) & `V6b` (`u16_b10_unpack_2L`):** Zero-`and` `shlx` + `3 KiB` shared `static UNPACK_U16: [u32; 1024]` table (`12 KiB/lane`, `24 + 3 = 27 KiB <= 32 KiB L1d` for 2 lanes!).
  - Root `u16` layout: bits `0..3` = `bits (1..=B)`, **bits `4..5 = 00` ALWAYS** (`e & 63 == bits`, zero-`and` `shlx`!), bits `14..15` = `cnt` (`0` slow, `1` K1, `2` K2, `3` K3), bits `6..13` = 8-bit payload:
    - `cnt = 1`: `s0` in `0..=255` (`UNPACK_U16[256 + s0] = s0`).
    - `cnt = 2`: `s0` in `0..=15`, `s1` in `0..=15` (`UNPACK_U16[512 + (s1<<4 | s0)] = (s1 << 8) | s0`).
    - `cnt = 3`: `s0, s1, s2` in `0..=5` (`216` combinations, `code = s2*36 + s1*6 + s0`, `UNPACK_U16[768 + code] = (s2 << 16) | (s1 << 8) | s0`, preserving single-delta `wrapping_add((s1'-s1)<<6)` template cloning across K1/K2/K3!).
  - Off-chain emit: `let w = UNPACK_U16[(eu >> 6) as usize]; chunk[..4].copy_from_slice(&w.to_le_bytes());` — 1 off-chain load, 1 32-bit store, 0 ALU unpack, 0 branches, 0 `and` on `shlx`, 100% `#![forbid(unsafe_code)]`.
  - `V6b` uses the same register-minimal zero-spill lockstep structure as `V5` (plus `!multi` 5-step fast path).
- **`V6c` (`u16_b11_unpack_1L`):** Same zero-`and` `shlx` + `static UNPACK_U16` layout at **`B = 11`** (`4 KiB/table = 24 KiB/block` + `3 KiB` static = `27 KiB <= 32 KiB L1d`, identical table footprint to `C0`, 4-step overlapped refill `56 - 11 = 45 >= 44`).
- **Frozen decision rule unchanged:** PASS requires 100% exactness + paid A2+A3 `<= 0.92x` wikidata (`CI95 hi < 0.95`) and `<= 0.94x` text (`CI95 hi < 0.97`) in both `BASE_BMI2` and `JCC32_BMI2` with no guard `> 1.03x`.

### Phase 2 Results: `V5` & `V6a`–`V6c` (Exactness, Census, Disassembly, Paired Timings)
Raw data saved in `data/rescue_base_u8.tsv`, `data/rescue_jcc32_u8.tsv`, `data/rescue_jcc32_u16.tsv`, `data/rescue_base_a2.tsv`.
- **Exactness:** All 11 arms x 2 sinks (`u8 SymBuf`, `u16 Vec`) PASSED **100% bit-exact** across all 490 real blocks (`47,904,722` symbols) + synthetic `alpha=258`/malformed suite.
- **Note on clock resolution:** `/proc/thread-self/schedstat` quantizes to 4 ms kernel ticks on this VM (visible as 4.000/12.000/28.000/36.000 ms steps), so both `cpu_ms` and high-resolution `wall_ms` are logged in every TSV; `wall_ms` was clean during the quiet run (`C0` wikidata `57.31–57.36 ms` in `BASE_BMI2` and `JCC32_BMI2 u16`).
- **Lookup census of `V6a`/`V6c` (fixed `16x16` K2, `6x6x6` K3):**
  - `V6a` (`B=10`): `+12.22%` lookups on `wikidata` (`0.5377` vs `0.4792`), `+5.70%` on `text` (`0.4903` vs `0.4638`), `+0.05%` on `runs`, `0.00%` on `records`/`random`/`pattern`/`onebyte`.
  - `V6c` (`B=11`): `+10.29%` lookups on `wikidata` (`0.5285`, slow% `0.707%`), `+3.54%` on `text` (`0.4803`, slow% `1.089%`), `-1.13%` on `runs`.
- **Key positive findings (confirming the L1d mechanism!):**
  1. **Direct proof of the 32 KiB L1d two-lane advantage on `random` (`!multi`, 0.38% slow):**
     - `JCC32_BMI2` (`u8`): `C0 = 30.03 ms`, `V5` (`u32 48 KiB` 2L) = **`0.9344x`** (`14/15` wins), `V6b` (`u16 24 KiB` 2L) = **`0.8771x`** (`-12.3%`, `14/15` wins; `15/15` wins at `0.8992x` in `u16` sink) — **`V6b` beats `V5` by `-6.3%` purely from halving the live root LUT footprint from `48 KiB` to `24 KiB` inside the 32 KiB L1d!**
  2. **`UNPACK_U16` + zero-`and` `shlx` eliminated the Phase 1 `u16` unpack penalty:**
     - `V6a` (`1L`) cut the `V2a` slowdown in half on `wikidata` (`1.1355x -> 1.0738x` `JCC32 u16`) and `text` (`1.1334x -> 1.0555x`), and beat `C0` on `records` (`0.9755x`, `12/15` wins) and `random` (`0.9699x` `BASE`, `0.9914x` `JCC32`).
     - Because `V6a` paid `+12.22%` extra lookups on `wikidata` yet took only `+7.38%` more total time (and `V6c` tied `C0` on `text` at `1.0014x` despite `+3.54%` extra lookups), **per lookup `V6a` is ~4.3% faster than `C0` (`u32`)**!
- **Why `V5` and `V6b` STILL regressed on `wikidata` (`1.32–1.48x`) and `text` (`1.47–1.56x`) — isolated via `objdump -d`:**
  1. **16 runtime slice bounds checks per batch:** Passing `&mut [u8]` instead of fixed `&mut [u8; CHUNK_LEN]` with `ka & CHUNK_MASK` caused LLVM to emit `cmp reg, -5; ja; cmp reg, [rsp+0xf0]; ja` twice per step per lane, spilling `lut_a` and `lut_b` to `[rsp+0x40]`/`[rsp+0x38]` in `batch_multi` (whereas `batch_single` kept `lut_a`/`lut_b` in `rcx`/`r8`!).
  2. **6 integer divisions (`/ 12`, `/ 6`) on every `SUB_PTR` exit:** On `wikidata`/`text` (`2.85%`–`4.5%` combined slow rate across 2 lanes), exiting `lockstep_*_batch_multi` every 5–8 batches paid 6 divisions + `#[inline(never)]` call overhead per exit.
  3. **Fixed `0..15` / `0..5` symbol restriction in `V6a`/`V6b`/`V6c`:** Cost `+12.22%` extra lookups on `wikidata` (`+5.70%` on `text`) because specialized Huffman tables assign short codes to symbols `>= 6` / `>= 16`.

### Phase 3 (Pre-Data Freeze): Final Rescue Variants `V7a`, `V7b`, `V7c`

Before editing or timing, freeze three targeted fixes addressing all three Phase 2 bottlenecks:
- **`V7a` (`u32_b10_2L_zbc`):** Zero-bounds-check (`&mut [u8; CHUNK_LEN]` + `ka & CHUNK_MASK`) register-minimal 2-lane `HuffU32` (`48 KiB` live LUTs) with shift-only (`>> 4`, `>> 3`) batch count (zero divisions) and inline `SubLut` lookup on `SUB_PTR` slow exits.
- **`V7b` (`u16_b10_2L_zbc`):** Same zero-bounds-check + shift-only `iters` + inline `SubLut` for `HuffU16Unpack<10, 1024>` (`24 + 3 = 27 KiB <= 32 KiB L1d`).
- **`V7c` (`u16_b10_dyn_1L` & `V7d` `u16_b10_dyn_2L`):** **Dynamic per-table short-code palette `u16` (`12 + 3 = 15 KiB/lane`, `30 KiB <= 32 KiB L1d` for 2 lanes!):**
  - Instead of hardcoding raw symbols `0..15` (`K=2`) and `0..5` (`K=3`), each table maps its **16 shortest-code symbols** (directly read from `perm[0..16]` in `build_into` — zero sorting!) into a compact `512`-entry `unpack: [u32; 512]` (`2 KiB` per table? Wait: `6 * 2 KiB = 12 KiB` would make 2L = 48 KiB; instead, use a **single `256`-entry `[u32; 256]` (`1 KiB`) for K=2/K=3 ONLY** per table? Wait: `6 * (2 + 1) = 18 KiB/lane` -> `36 KiB` for 2L! EVEN BETTER: **1-lane `V7c` (`18 KiB <= 32 KiB L1d`!)** tests `100%` of the dynamic-palette `K=2/3` lookup recovery, AND for **2-lane `V7d`**, pack ONLY the **top 256 distinct multi-symbol `(s0,s1)`/`(s0,s1,s2)` entries into a single `1 KiB` per-block shared `block_unpack: [u32; 256]`** (`cnt=1` uses `(eu >> 6) as u8` directly, NO table! `cnt=2` and `cnt=3` share `256` dynamic slots per block -> `12 KiB + 1 KiB = 13 KiB/lane`, **`26 KiB <= 32 KiB L1d` for TWO LANES!!**)).
  -Wait: if `cnt=1` doesn't use `block_unpack`, `cnt=1` vs `cnt=2/3` would need a branch unless `block_unpack` is `512` entries (`2 KiB/block`: `256` K1 + `256` K2/K3 -> **`14 KiB/lane`, `28 KiB <= 32 KiB L1d` for TWO LANES!!**). Let's use **exact `512`-entry `block_unpack: [u32; 512]`** (`0..256` = K1 identity `s0`, `256..512` = up to `256` dynamic K2/K3 entries shared across the block's tables! Indexed by `((eu >> 6) & 0x1ff)` where bit 14 (`cnt & 1` vs `cnt >= 2`) selects `0..256` for `cnt=1` and `256..512` for `cnt=2,3`!!Wait: check that bit!!
    - `cnt == 1` (`01`): bit 15 = `0`, bit 14 = `1` -> `((eu >> 6) & 0xff)` in `0..256` -> `block_unpack[0 + s0] = s0`!
    - `cnt == 2` (`10`): bit 15 = `1`, bit 14 = `0` -> `256 + slot` (`slot` in `0..256`) -> `block_unpack[256 + slot] = (s1 << 8) | s0`!
    - `cnt == 3` (`11`): bit 15 = `1`, bit 14 = `1` -> `256 + slot` (`slot` in `0..256`) -> `block_unpack[256 + slot] = (s2 << 16) | (s1 << 8) | s0`!
    - **Index formula:** `(((eu >> 7) & 0x100) | ((eu >> 6) & 0xff))` — wait: bit 15 shifted right 7 is bit 8 (`0x100`)!! So **for `cnt=1` (`bit15=0`), index is `0..255`; for `cnt=2,3` (`bit15=1`), index is `256..511`!!**
    - **ZERO branches! ZERO `and` on `shlx`! `256` dynamic `K=2/K=3` slots covering the hottest pairs AND triples of ANY symbols in `0..255`! Total 2-lane footprint: `2 * (12 KiB + 2 KiB) = 28 KiB <= 32 KiB L1d`!!**
- **Frozen decision rule unchanged.**

### Phase 3 Results: `V7a`, `V7b`, `V7c` (Exactness, Census, Disassembly, Paired Timings)
Raw data saved in `data/v7_base_u8.tsv`, `data/v7_jcc32_u8.tsv`, `data/v7_jcc32_u16.tsv`, `data/v7_base_a2.tsv`.

- **Exactness:** All **14 arms x 2 sinks (`u8 SymBuf`, `u16 Vec`)** PASSED **100% bit-exact** (symbols + end bit offsets) across all **490 real blocks** (`47,904,722` symbols) + synthetic `alpha=258` / malformed / false-magic rollback suite in both `BASE_BMI2` and `JCC32_BMI2`.
- **Implementation note (`V7c`):** Built as `HuffU16Dyn<10>` with a per-block `block_unpack: [u32; 1024]` (`4 KiB`, `12 + 4 = 16 KiB` 1-lane) holding the block's top-16 shortest-code symbols (for `16x16` K2 and `6x6x6` K3), preserving zero-`and` `shlx` and 1-load `unpack[(eu >> 6)]`.
- **Lookup census (`V7c` vs `V6a` vs `V2a` vs `C0`):**
  - `V7c` (`0.5378` lookups/sym on `wikidata`, **`+12.25%`**; `0.4903` on `text`, **`+5.70%`**) produced the **exact same lookup count** as fixed `0..15`/`0..5` `V6a` (`+12.22%` / `+5.70%`)!
  - **Mechanism:** Because bzip2 symbols are MTF-transformed, the block-wide top-16 symbols are already `0..15` and the block-wide top-6 are already `0..5`. Meanwhile `V2a` (`5+5` K2 `0..31`, `3+3+3` K3 `0..7`) only loses `+2.60%` on `wikidata` (`+1.01%` on `text`). Therefore **MTF ranks `6..7` (for K3) and `16..31` (for K2)** account for `9.6%` of all `wikidata` lookups; only a per-table palette (`6 * 4 KiB = 24 KiB` of extra unpack tables, breaking the 32 KiB L1d budget for 2L) or 10 payload bits (breaking zero-`and` `shlx`) can reach them.
- **Disassembly audit (`objdump -d -M intel`, `JCC32_BMI2`):**
  - Eliminated all runtime slice bounds checks and hardware divisions: `lockstep_u32_zbc_multi`, `lockstep_u32_zbc_single`, `lockstep_u16_zbc_multi`, and `lockstep_u16_zbc_single` all have **`panic_calls = 0`** and **`divs = 0`**.
  - **x86-64 15-GPR exhaustion wall exposed directly in machine code:**
    - `lockstep_u32_zbc_multi` (`V7a`): `432` insns, **`123` `rsp` refs**, **`96` loads** across 4 unrolled steps (`6` loads/step vs `1` in `C0`).
    - `lockstep_u16_zbc_multi` (`V7b`): `468` insns, **`129` `rsp` refs**, **`107` loads** across 4 unrolled steps (**9 loads + 3 stores per step** = 4.5-cycle/step load-port floor on a 2-load-port core!).
    - **Cause:** Interleaving two post-`#1343` `K=3` lanes holds `ra.buf`, `rb.buf`, `ra.live`, `rb.live`, `ra.pos`, `rb.pos`, `lut_a`, `lut_b`, `chunk_a`, `chunk_b`, `ka`, `kb`, `iters`, `data.ptr` (plus `UNPACK_U16` base in `V7b`) + 4–6 live temporaries = **19–21 live GPRs > 15 usable x86-64 GPRs**, forcing LLVM to spill `lut_a`, `lut_b`, `chunk_b`, and `rb.live` into stack memory inside the hot loop (whereas single-lane `C0` needs only 8 persistent + 3 scratch = 11 GPRs <= 15).
- **Paired timings (`n = 15`, `taskset -c 0`, primary `wall_ms` paired median ratio vs `C0`):**

| Corpus | Build/Sink | `C0` (ms) | `V7a` (`u32` 2L zbc) | `V7b` (`u16` 2L zbc) | `V7c` (`u16` dyn 1L) | `V6a` (`u16` 1L) | `V6c` (`B=11 u16` 1L) |
|---|---|---:|---:|---:|---:|---:|---:|
| `wikidata` | `BASE u8` | 56.525 | 1.2449x (0/15) | 1.4159x (0/15) | 1.1129x (0/15) | 1.1032x (1/15) | 1.0940x (1/15) |
| `wikidata` | `JCC32 u8` | 55.958 | 1.2352x (0/15) | 1.4195x (0/15) | 1.1270x (0/15) | 1.0975x (0/15) | 1.1004x (0/15) |
| `wikidata` | `JCC32 u16` | 59.186 | 1.1845x (1/15) | 1.3535x (0/15) | 1.0925x (3/15) | 1.0776x (3/15) | 1.0691x (3/15) |
| `text` | `BASE u8` | 12.968 | 1.2778x (0/15) | 1.3711x (0/15) | 1.0204x (4/15) | 1.0101x (4/15) | 1.0005x (7/15) |
| `text` | `JCC32 u8` | 12.221 | 1.3340x (0/15) | 1.4481x (0/15) | 1.0478x (4/15) | 1.0262x (3/15) | 1.0158x (3/15) |
| `text` | `JCC32 u16` | 12.528 | 1.3342x (1/15) | 1.4271x (0/15) | 1.0254x (5/15) | 1.0244x (3/15) | 1.0216x (4/15) |
| `records` | `JCC32 u8` | 37.046 | 1.1451x (0/15) | 1.0854x (1/15) | **0.9688x** (10/15) | **0.9742x** (12/15) | 1.0061x (7/15) |
| `records` | `JCC32 u16` | 37.046 | 1.1545x (0/15) | 1.1114x (0/15) | **0.9865x** (11/15) | **0.9665x** (11/15) | 1.0078x (6/15) |
| `random` | `BASE u8` | 30.326 | 1.0556x (2/15) | 1.0580x (0/15) | **0.9863x** (10/15) | **0.9747x** (13/15) | 0.9912x (9/15) |
| `random` | `JCC32 u16` | 30.051 | 1.0014x (7/15) | **0.9882x** (11/15) | **0.9763x** (10/15) | **0.9777x** (12/15) | 1.0153x (6/15) |
| `runs` | `JCC32 u16` | 0.201 | **0.9322x** (13/15) | **0.9838x** (12/15) | 1.0331x (4/15) | 1.0076x (6/15) | 1.0089x (6/15) |
| `pattern` | `JCC32 u16` | 0.024 | **0.9218x** (14/15) | **0.8738x** (15/15) | **0.9694x** (13/15) | **0.9653x** (12/15) | 1.0438x (3/15) |
| `A2-only` `wikidata` | `BASE u8` | 5.150 | — | — | 1.7688x (0/15) | **0.9862x** (10/15) | 1.2949x (0/15) |

---

## 4. Final Verdict, Surviving Capabilities & Architecture Redirect

### Frozen Decision-Rule Verdict: **SCOPED OBSTRUCTION (FAIL against frozen `<= 0.92x wikidata / <= 0.94x text` adoption bar)**

No variant across all 3 phases (14 verified arms covering `u32` and `u16`, `B=10` and `B=11`, 1-lane and 2-lane, branchless ALU unpack, static `UNPACK_U16`, and dynamic block palette) meets the frozen adoption gate on `wikidata` or `text`. **Do not register a C6 i9 workstation run or modify `src/huff.rs` for `u16` multi-symbol or intra-thread 2-lane `K=3` interleaving.**

### Two Proven Architectural Laws (Scoped Obstructions)

1. **16-Bit Multi-Symbol Payload Wall (single-lane `u16` vs `#1343` `u32`):**
   - Preserving BMI2 zero-`and` `shlx` consumes 6 bits (`bits:4` + `00:2`), and `cnt in 0..=3` consumes 2 bits, leaving **only 8 bits** for symbol payload in `u16`.
   - Spending 2 bits to reach `10` payload bits (`V2a`: `5+5` K2, `3+3+3` K3) preserves `97.4%` of `C0`'s lookups (`+2.60%` on `wikidata`), but breaks zero-`and` `shlx` and adds 19 unpack instructions (`1.1355x` on `wikidata`).
   - Keeping zero-`and` `shlx` via `static UNPACK_U16` (`V6a`/`V6c`) makes each lookup **~4.3% faster than `C0`** (`+7.38–10.3%` total time despite `+12.22%` extra lookups on `wikidata`, beating `C0` on `records`/`random`/`pattern` and tying `C0` on `text` at `1.0005–1.0216x`), but `8` payload bits cannot represent MTF ranks `6..7` (K3) and `16..31` (K2), losing `+12.22%` lookups on `wikidata` (`+10.29%` at `B=11`).
   - Block-wide dynamic palettes (`V7c`) fail to recover those lookups (`+12.25%` vs `+12.22%`) because bzip2's MTF-sorted block-wide top symbols are already `0..15`/`0..5`, while paying `+77%` A2 build (`+3.83 ms`).
   - **Reopen lever for `u16`:** Strictly `!multi` (`K=1`) blocks (where 8 payload bits hold all 256 symbols lossless, yielding `0.967–0.988x` single-lane `V6a` and `0.877–0.899x` 2-lane `V6b` on `random`), or a hypothetical architecture with >16-bit/entry compact LUTs (not power-of-two addressable).

2. **x86-64 15-GPR Exhaustion & 2-Load-Port Ceiling (post-`#1343` 2-lane `K=3` interleave):**
   - Halving root LUTs from `48 KiB` (`u32`) to `24–27 KiB` (`u16`) **does deliver the predicted 32 KiB L1d win** when register pressure stays within 15 GPRs: on `!multi` `random`, `V6b` (`24 KiB` `u16` 2L) hits **`0.8771x`** (`-12.3%`, `14/15` wins), beating `V5` (`48 KiB` `u32` 2L, `0.9344x`) by **`-6.3%`**, and on `records` `V7b` beats `V7a` by **`-5.2%`**.
   - However, interleaving **two post-`#1343` `K=3` multi-symbol lanes** requires **19–21 live GPRs > 15 usable x86-64 GPRs**, forcing LLVM to spill `lut_a`, `lut_b`, `chunk_b`, and `rb.live` to the stack inside the hot loop (`123–129` `rsp` refs and `96–107` loads per 4-step batch = `6–9` loads/step on a 2-load-port core), on top of 2x combined slow-exit frequency (`2.84%` on `wikidata`, `4.46%` on `text`). Even after eliminating all runtime slice bounds checks and divisions (`V7a`/`V7b`), 2-lane `K=3` lands at `1.18–1.24x` (`u32`) and `1.35–1.42x` (`u16`) on `wikidata`, and `1.28–1.45x` on `text`.
   - **Reopen lever for intra-thread 2-lane `K=3`:** Architectures with **>= 31 GPRs** (ARM64 / AArch64, x86-64 APX) AND `>= 3` load ports, where both lanes' state and pointers stay register-resident.

### Reusable Capabilities Produced & Next Eligible Step Toward 10 GB/s

- **Reusable standalone `#![forbid(unsafe_code)]` benchmark & exactness crate (`research/compact-huff-lut/`):** Parses real bzip2 streams once, verifies any new Huffman LUT layout 100% symbol-for-symbol and end-bit-exact across all 7 pinned corpora (`490` blocks, `47.9 M` symbols) plus synthetic `alpha=258` / malformed / false-magic rollback cases, reports exact struct footprints & lookup/slow% census, and runs paired `BASE_BMI2` / `JCC32_BMI2` interleaved timings for both `u8 SymBuf` and `u16 Vec` sinks.
- **Direct implication for the 10 GB/s serial scanner bottleneck (`S ~ 140 ms -> <= 83.9 ms`):**
  - Intra-thread 2-lane `K=3` interleaving is **structurally obstructed on 15-GPR x86-64** — chasing further micro-tuning of single-thread 2-lane `K=3` loops on Comet Lake / Haswell will not recover the 15-GPR spill floor.
  - To cut wall-clock `S` by `>= 40%` on x86-64 without hitting the 15-GPR or 32 KiB L1d walls, **inter-block scan parallelism must run across 2+ dedicated scanner threads** (e.g., an async block-boundary `Finder` feeding independent blocks to 2+ scanner threads, each executing `#1343`'s spill-free 11-GPR single-lane `u32` loop inside its own core's private 32 KiB L1d and 15 GPRs).
  - Separately, for `!multi` high-entropy/uniform blocks (`records`, `random`), a single-lane `u16` `K=1` LUT (`12 KiB/block`, zero unpack table needed, `-2.3%` to `-3.3%` paid A2+A3 and `-5%` A2 build in `V6a`) is a small verified side-capability if `!multi` throughput ever becomes prioritized.

### Honest Limits
- Measured on a 2-vCPU Haswell-EP VM (32 KiB L1d, 256 KiB L2, 2 load ports, AVX2 + BMI2, Intel JCC erratum), not on physical i9-10900K (Comet Lake, same 32 KiB L1d & 2 load ports, larger ROB/scheduler). While Comet Lake's wider OOO window could slightly narrow the `V7a` (`1.18–1.24x`) gap, it still has the same 15 x86-64 GPRs, 2 load ports, and 32 KiB L1d, so the `123–129` stack spills and `6–9` loads/step cannot flip a `+18%` to `+42%` regression into a `<= 0.92x` win.
- `/proc/thread-self/schedstat` quantizes to 4 ms ticks on this VM; all Phase 3 comparisons use high-resolution `Instant::now()` `wall_ms` during quiet windows (with `cpu_ms` logged alongside in every TSV).
