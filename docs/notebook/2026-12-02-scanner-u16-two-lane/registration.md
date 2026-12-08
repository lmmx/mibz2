# Pre-Data Registration: Compact `u16` `B=10` Multi-Lane Huffman Scanner Investigation

*Frozen before data: 2 December 2026. Consolidation evaluation under claim `scanner-two-lane-interleave` (session `6a292811788e`), pinned against `origin/master` commit `edadb7ed898569fe1a6450864fa96a06fa1a3696` (`v0.5.23` + `#1117` A2 + `#1343` `B=10` `K=3` `u32` 4-step overlapped refill). Local VM diagnostic only — NOT i9-10900K adoption evidence.*

## 1. Research Question

`scanner-two-lane-interleave` Step 1 (`docs/notebook/2026-11-28-scanner-two-lane-interleave-step1.md`, `82ddf946`, pre-`#1343`) established a **32 KiB L1d Pareto trap** on 32 KiB L1d / 2-load-port x86-64 (Haswell-EP VM and Comet Lake i9-10900K):
- At `B = 10` (`u32`, `4 KiB/table`, `12 × 4 KiB = 48 KiB > 32 KiB` L1d), helper-finder two-lane missed Step 1 (`wikidata` `0.949–0.950×`, `text` `1.013–1.025×`).
- At `B = 9` (`u32`, `2 KiB/table`, `12 × 2 KiB = 24 KiB < 32 KiB` L1d), uniform corpora dropped `-4.4` to `-8.4 pp` (`random` `0.880×`, `records` `0.942×`), proving L1d residency pays, while skewed corpora regressed (`wikidata` `0.988×`, `text` `1.063×`, `runs` `1.48×`) because shrinking bit width lost multi-symbol pairs and doubled slow exits.

The claim's 29 November consolidation explicitly specified its reopening lever:
> *Reopen only on a distinct lever that removes the L1d trap for skewed corpora. Candidates: a two-lane-only root layout keeping both lanes' hot tables within about 28 KiB without losing K = 2/3 packing on skewed codes (e.g. shared root entries for identical code-length tables, or u16 roots with K-packing moved to a side table); or a per-block lane choice.*

**Question settled here:** Does shrinking **entry width** (`u32` → `u16`, `2 KiB/table`, `12 KiB/block`, **`24 KiB` for two blocks < `32 KiB` L1d**) while **preserving `B = 10` bit width** and `K = 1/2/3` (and optional `K = 4`) small-symbol packing break the 32 KiB L1d Pareto trap against **current `origin/master` (`edadb7ed`, `#1343` `K=3` `B=10` `u32` 4-step pipelined refill)** on both skewed (`wikidata`, `text`) and uniform (`random`, `records`) corpora?

## 2. Pinned Control, Inputs & Exactness Contract

- **Control (`C0_single_u32`):** verbatim `origin/master` (`edadb7ed`) `Huff` (`src/huff.rs`) + `block::read_item_with_scratch` (`src/block.rs`) + `Bits`/`Reg` (`src/bits.rs`) with `B = 10`, `K = 3` (`PAIR_GATE_SEL = 64`, `TRIPLE_GATE_SEL = 1024`), 4-step pipelined refill (`multi`) / 5-step (`!multi`), BMI2 dispatch, outputting `Vec<u16>`. Verified identical to production `mibz2::decode` on every corpus.
- **Matched `u8` output control (`C0_single_u32_u8`):** identical `#1343` `u32` single-lane control writing directly into `SymBuf { bytes: Vec<u8>, pos256: Vec<u32> }` so `u8` handover gains are never conflated with `u16` LUT or two-lane interleaving gains.
- **Pinned corpora:**
  1. `wikidata.bz2` (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 B, 431 real Wikidata blocks).
  2. `ab gen` scale 2 (`target/u16-corpora/`): `text.bz2`, `runs.bz2`, `random.bz2`, `records.bz2`, `onebyte.bz2`, `pattern.bz2` (all SHA-256 recorded in the investigation log).
- **Exactness checks (mandatory gate for every variant):**
  - 100% block-by-block, symbol-by-symbol, `crc`, `orig_ptr`, `seq_to_unseq`, `eob`, and final bit-position equality against `C0_single_u32` across all 7 corpora.
  - Adversarial synthetic parity: planted `BLOCK_MAGIC` (`0x3141_5926_5359`) inside compressed payload bits, truncated block, bad selector, bad Huffman code, `alpha = 258` with `sym == 256`, multi-stream concatenation.
- **Paid cost rule:** Every timed arm charges full paid `A2 + A3` (block header, in-use bitmap, MTF selectors, delta code lengths, table build, Huffman decode, and output writing). Both `HelperThread` (finder off the scanner thread's `CLOCK_THREAD_CPUTIME_ID`, matching the feeder-thread architecture) and `Inline` (finder charged on-thread) modes are measured and reported separately.

## 3. Candidate Family (Iterative Variants Inside One Investigation)

1. **Phase 0 (Deterministic Census, untimed):**
   - Exact `#1343` `B=10` dynamic lookup census across all 7 corpora: share of `K=1/2/3`, exact symbol value distributions inside `K=2` and `K=3`, coverage of `u16` bit-packings (`U1` zero-mask `bits 4..5 == 0` `K1(0..255) / K2(0..15,0..15) / K3(0..7,0..7,0..3)`, `U2` 4-symbol `0..3` burst or wider `K=2/3` with 10-bit payload, `U3` shared/identical-table frequency per block, and `SubLut` hit rate).
2. **Phase 1 & 2 (Executable Implementations & Paired Benchmarks):**
   - `C2L_u32`: Rolling two-lane lockstep with `#1343`'s `B=10` `u32` `K=3` tables (`48 KiB > 32 KiB` L1d) — post-`#1343` reproduction of the L1d trap.
   - `U1_1L` / `U1_2L`: `B=10` `u16` (`2 KiB/table`, `24 KiB` for two lanes `< 32 KiB` L1d), `bits 4..5 == 0` zero-mask `shlx`, `tag = e >> 14` (`0` slow with zero-waste `sub_off >> 1` `SUB_PTR`, `1` K=1 `0..255`, `2` K=2 `0..15 × 0..15`, `3` K=3 `0..7 × 0..7 × 0..3`), comparing BMI2 `_pdep_u32` unpack vs safe constant-LUT unpack, with inline `SubLut` hit (no batch abort on `11..=20`-bit codes).
   - `U2_*` (census-guided rescue/refinement): distinct encoding driven by Phase 0/Phase 1 findings (e.g., `K=4` `0..3` burst via `pdep 0x0303_0303`, wider `K=2`/`K=3` via 10-bit payload or tiny L1d side-table, or per-block adaptive `B=10 u16` / `B=9 u16` / 1-lane fallback).
   - `U*_u8`: matched direct `u8` `SymBuf` comparison against `C0_single_u32_u8`.

## 4. Build, Hardware & Frozen Decision Rule

- **Hardware:** hosted Linux VM (`Intel(R) Xeon(R) CPU @ 2.30GHz`, Haswell-EP class, 2 vCPUs, `32 KiB` L1d, `256 KiB` L2, AVX2 + BMI2).
- **Builds (`rustc 1.99.1`):**
  - `base`: `-C opt-level=3 -C codegen-units=16`
  - `jcc32`: `-C opt-level=3 -C codegen-units=16 -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`
- **Sampling:** `n = 17` interleaved rotated repeats per corpus per build; report paired median ratio (`cand / C0_single_u32`), 95% bootstrap/sign interval, win count (`wins / 17`), and min/max on `CLOCK_THREAD_CPUTIME_ID` (primary, immune to host preemption) plus wall-clock medians.
- **Disassembly audit (`objdump -dC`):** verify register residency of both lanes' critical shift-load-shift chains and `0 vzeroupper` in hot decode loops on both `base` and `jcc32`.
- **Frozen Decision Rule (never relaxed after data):**
  - **REOPEN-READY (PASS):** a `u16` two-lane variant (`HelperThread` finder, 100% exact, `0 vzeroupper`) achieves paired median thread-CPU ratio `<= 0.920×` on `wikidata`, `<= 0.940×` on `text`, and `<= 1.020×` on all 5 guard corpora (`runs`, `random`, `records`, `onebyte`, `pattern`) in **both** `base` and `jcc32`.
  - **CONDITIONAL (PARTIAL):** beats both `C0_single_u32` and `C2L_u32` on both `wikidata` and `text` with `<= 0.960×` on both and `<= 1.020×` on all 5 guards in both builds, without meeting the full `0.920 / 0.940` bar.
  - **STOP / DEFER:** otherwise — retain `scanner-two-lane-interleave` deferred at `idea` P5 (or narrow if a clean sub-lever such as single-lane `u16` or uniform `B=9 u16` survives), record a scoped row in `frontier/dead-ends.tsv`, and preserve all raw data and code.

## 5. Effort Budget

- Finite budget: up to 3 active hours within this single session; local VM compute only; zero `src/` edits, zero i9 queue actions, zero new spending.
