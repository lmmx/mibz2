# Huffman + RLE2 Bijective Run-Collapse Fusion (`A3 + M`)

**Started:** 2026-12-02  
**Base commit:** `e39395c0e94ae933d9c57c88ce839f5ea060d761` (`origin/master`, post-`v0.5.23`, `#1343` `K=3` `u8`-chunk `A3`, `#1274` `runs::front_avx2`, `#1775` default 4-lane forward emission)  
**Scope:** Standalone bounded capability investigation under `research/huffman-rle2-fusion/`. Zero root `src/` edits, zero dependency changes, zero workstation queue actions.

## 1. Research Question & Motivation

On the cited `v0.5.23` i9-10900K Wikidata x4 reference (`174.9 ms`, `4.80 GB/s`, 10T/8W), reaching the **10 GB/s** (`83.9 ms`) destination requires cutting both serial scanner demand `S` (`140.0 ms` -> `< 83.9 ms`) and worker demand `W/k` (`146.9 ms/w` -> `< 83.9 ms`), as well as relieving the cross-core L3 cache traffic that causes `99.4%` of 8W scanner slowdown (`origin/evidence` `1950f77f`).

Today, `S` (`src/huff.rs` + `src/block.rs`) and `M` (`src/runs.rs::front_avx2`) are separated by a raw symbol stream `syms: Vec<u16>` (`~47.6 MiB` per Wikidata copy, `~190.6 MiB` for Wikidata x4):
1. `Huff::decode_run` uses a `4 KiB` 10-bit root LUT capped at `K = 3` symbols per lookup. Even when `RUNA` (`0`) and `RUNB` (`1`) have 1–3 bit Huffman codes and a 10-bit window holds 4–10 consecutive `RUNA`/`RUNB` symbols, `K = 3` stops at 3 symbols.
2. `S` writes every decoded `RUNA`/`RUNB` symbol into `syms`, transferring them across cores through `Shared`.
3. Workers then run `runs::front_avx2` Pass 1 over all symbols to construct `lit`/`one` bitmaps, followed by Pass 2 scanning bitmaps and reconstructing bijective base-2 run lengths before executing MTF.

**Algebraic observation (bijective base-2 linearity):** Any sequence of $m$ `RUNA`/`RUNB` symbols $(d_0, \dots, d_{m-1}) \in \{0, 1\}^m$ starting at run-weight exponent $p$ (weight $2^p$) adds:
$$\Delta\text{run} = 2^p \sum_{i=0}^{m-1} (d_i + 1)\,2^i = V \ll p, \qquad p' = p + m$$
where $V \in [0, 2^{11} - 2] = [0, 2046]$ (11 bits) and $m \in [0, 10]$ (4 bits) depend *only* on the prefix bits, never on $p$. Up to **10 `RUNA`/`RUNB` symbols** (plus an optional terminating literal) therefore pack into the **same 32-bit `B = 10` (`4 KiB`) L1d-resident LUT entry** as shipped `K = 3`.

**Question:** Does collapsing `RUNA`/`RUNB` directly inside the `4 KiB` `B = 10` Huffman LUT and handing a compact RLE2-collapsed token stream to a bitmap-free MTF consumer cut paid `S` (`A2 + A3`), handover memory traffic, and paid `S + M` (`A2 + A3 + front`) on real Wikidata and guard corpora without regressing literal-heavy blocks?

## 2. Frozen Pre-Data Contract, Variants, Decision Rule & Budget

*Frozen prior to collecting any census or timing data.*

### Control & Paid Scope
- **Control (`ctrl`):** Production `mibz2::block::read_item_with_scratch` (`A2` + `A3`, runtime BMI2 enabled) followed by `mibz2::runs::front` (`M`, runtime AVX2+BMI1+BMI2+LZCNT+POPCNT) on `takes_runs` blocks and `mibz2::mtf::mtf` on column blocks, invoked directly from the pinned repository crate (`e39395c0`).
- **Paid candidate scope:** Every candidate is charged in full for:
  1. `A2`: block header, selector MTF, code-length decoding, and full LUT/SubLut construction (including any extra passes for run-collapsed entries).
  2. `A3`: Huffman decode + run-collapse state maintenance + staging/flushing into the candidate's handover buffer.
  3. `M`: worker consumer producing the exact same `Runs` output `(runs: Vec<u16>, counts: [u32; 256], n: usize)` on `takes_runs` blocks (and exact column/symbol equivalence on non-`takes_runs` blocks).
  4. Handover buffer bytes written per corpus and peak/persistent per-block scratch memory.
- **No free intermediates:** No pre-built tables, no omitted validation, no relaxed error semantics.

### Exactness Contract
Every candidate must match the control bit-for-bit on:
1. All blocks of all 7 corpora: `wikidata` (`bench/wikidata.json` real dump windows), `text`, `runs`, `records`, `random`, `pattern`, `onebyte` (`ab gen`, scale 1):
   - exact `Runs` record slice `runs: &[u16]`, `counts: [u32; 256]`, and row count `n` on every `takes_runs` block;
   - exact decoded MTF column (and/or expanded symbol stream) on every non-`takes_runs` block;
   - exact end-of-block bit position (`Bits` cursor) and block CRC/orig_ptr.
2. Deterministic edge & malformed-input cases:
   - `RUNA`/`RUNB` streaks crossing 50-symbol Huffman selector group boundaries (both same-selector coalesced and distinct-selector transitions);
   - leading `RUNA`/`RUNB` before the first literal, trailing `RUNA`/`RUNB` immediately before `EOB`, empty block (immediate `EOB`);
   - `alpha == 258` with literal `sym == 256`;
   - `RunTooLong` (`>= 22` consecutive `RUNA`/`RUNB` symbols / weight `>= 2*1024*1024`), `BlockTooLong`, `BadHuffmanCode`, `Truncated`, `SelectorOverrun`.

### Measurement Controls
- Hardware: local VM (Intel Xeon Haswell-EP, AVX2 + BMI1/BMI2 + LZCNT + POPCNT). Local timings are diagnostic and never claimed as i9-10900K target gains.
- Build controls: both portable `base` (`-C opt-level=3 -C lto=fat -C codegen-units=1`) and Intel JCC-32B aligned (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`).
- Cache controls: sequential full-corpus passes (warm L1/L2) plus explicit L3/buffer-cold measurements (separate per-block handover buffers / cache-flush control where applicable).
- Pairing: `n >= 11` alternating pairs (`ctrl`, `cand`, `cand`, `ctrl`, ...), reporting raw medians, min/max, and 95% confidence interval of paired log-ratios.

### Planned Variants (Append-Only)
- **Phase 0 (Structural Census):** Exact symbol mix (`RUNA`/`RUNB` fraction, code lengths, streak lengths), exact lookup counts (`ctrl` `K=3` vs run-collapsed LUT variants), and handover buffer sizes across all 7 corpora.
- **V1 (`rle2-uniform-branchless`):** Pure branchless 32-bit `B=10` LUT (`4 KiB`/table) collapsing up to 10 `RUNA`/`RUNB`s + optional terminating literal into `Vec<u32>` `(zero_run << 8) | lit`, paired with a bitmap-free AVX2 `(f0, f1)` MTF consumer.
- **V2 (`rle2-hybrid-k3`):** Dual-tag 32-bit `B=10` LUT (`4 KiB`/table) combining up to 10 `RUNA`/`RUNB`s + optional literal (tag `1`) with up to 3 consecutive literals (tags `2`/`3`, matching shipped `K=3` on literal-heavy streaks), emitting a compact handover representation so literal-heavy blocks do not pay 4 bytes/literal or lose multi-literal throughput.
- **V3+ (Diagnostic-driven rescue):** Distinct refinement driven by V1/V2 bottlenecks (e.g., compact byte-stream + sparse run-len handover, adaptive per-table run-collapse gating when `min(len[0], len[1]) <= 4`, or 64-bit batched refill tuning).

### Frozen Decision Rule
- **PASS (promising capability -> file `idea` claim with frozen stop test):** 100% exact across all 7 corpora and synthetic/malformed cases, AND on `wikidata` across both `base` and `JCC-32B`:
  - EITHER paid `S` (`A2+A3`) `<= 0.950` (95% CI upper bound) AND paid `S+M` `<= 0.920` (95% CI upper bound),
  - OR paid `S+M` `<= 0.880` (95% CI upper bound) with paid `S` `<= 1.010` AND handover bytes `<= 0.45x` of shipped `Vec<u16>` (beating `u8`'s `0.50x`),
  - AND no guard corpus (`text`, `runs`, `records`, `random`, `pattern`, `onebyte`) has paid `S+M` 95% CI lower bound `> 1.050`.
- **SCOPED OBSTRUCTION / STOP:** If no distinct variant clears the bar within budget, preserve all code, raw measurements, and exact failure mechanism, and record a scoped dead-end entry in `frontier/dead-ends.tsv`.

### Finite Budget
- Up to 4 active work hours (or current session lifecycle limit), local VM compute only. Effort consumed will be recorded at every checkpoint.
