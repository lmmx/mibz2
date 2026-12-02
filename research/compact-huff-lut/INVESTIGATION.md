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

*(Results will be appended below in chronological order as each phase completes.)*
