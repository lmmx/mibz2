# Registration: Settling the Multi-Block Register-Only Huffman Disagreement (6a)

- **Claim ID:** `decoder-composition--huffman-register-disagreement`
- **Mechanism:** `register-canonical-multiblock-huffman`
- **Base commit:** `21a7b15bc0856cf9a6d7481130f632b470e3d833`
- **Status:** Frozen before any timing.

## Question

Two independent moonshot lists reported conflicting timings for register-only multi-block SIMD canonical Huffman decoding:
- **Neon (#1):** 8-lane register-only canonical SIMD Huffman draft measured at **1.28–1.35 ns/symbol** (with naive refill), projecting 0.25–0.40 ns/sym at 16 lanes.
- **Carbon (rejected candidate / #11):** 16-block word-planar AVX2 canonical-threshold Huffman measured at **6.74 ns/symbol** (`JCC-32B`), ~3x slower than shipped scalar 3-symbol `LUT10`.

We rebuild both designs (plus a best-effort optimized 16-lane register-only canonical variant combining vector refill and register `vpshufb` perm lookup) symbol-exact on the exact same real blocks, same harness, and both **default** and **32-byte branch-aligned (`JCC-32B`, `-C llvm-args=-x86-branches-within-32B-boundaries`)** builds, charging all setup (header parsing, canonical limit/base/perm table construction, bit-buffer initialization, group switches) and fresh output memory.

Specifically:
1. Which design wins (Neon 8-lane register-only vs Carbon 16-block word-planar vs optimized 16-lane register-only) and **why** (quantifying bit-buffer refill cost, threshold sweep cost, `perm` lookup/gather vs `vpshufb`, rare long-code escape rate, and single-symbol vs shipped `K=3` 2.08 sym/lookup)?
2. Does any exact register-only multi-block canonical Huffman design clear the frozen kill rule against shipped `mibz2::stream::Scanner` (A3 `K=3` `LUT10`)?

## Exactness & Safety Contract

- Prototype lives strictly outside `src/` under `research/composition-probes/huffman-register-disagreement/probe/`.
- Every arm must produce **100% symbol-exact** output matching shipped `mibz2::stream::Scanner` on every block of every tested corpus (and verify full block CRC / byte-exactness via `mibz2` decode parity, plus malformed/truncated input rejection).
- No CPU-name gates, no `src/` edits.
- All costs charged: block framing/header parse, canonical table build, bit-buffer setup, group switches, symbol emission, and fresh output allocation.

## Corpora

1. **Wikidata (`wikidata.bz2`):** rebuilt from `bench-data` windows via `bench/wikidata.py`, SHA-256 `82f65ace...` (431 blocks, ~24.98M symbols).
2. **Non-Wikidata (`docs_md.bz2`):** `bzip2 -9` of repository `docs/**/*.md` (text/prose).
3. **Non-Wikidata (`rust_src.bz2`):** `bzip2 -9` of repository `src/**/*.rs` + `research/**/*.rs` (source code).

## Arms

1. **`shipped`**: Shipped `mibz2::stream::Scanner` (A2 tables + A3 `K=3` `LUT10` + framing, paid total and decode-only).
2. **`neon_8lane_reg`**: 8-lane register-only canonical SIMD Huffman (Neon #1 design): 8 blocks in AVX2 lanes, register-held `limit[]` / `base[]` prefix comparisons (`vpcmpgtw`) + `vpshufb` register `perm[0..32]` lookup for short codes (`len <= 8, perm_idx < 32`), scalar escape for rare long/high-index codes, exact 50-symbol group switches.
3. **`carbon_16lane_word`**: 16-block word-planar AVX2 canonical-threshold Huffman (Carbon rejected design): 16 blocks in 16x16-bit YMM lanes, 16 scalar bit-buffer refills, 11 canonical threshold sweeps (`vpcmpgtw`), and `perm` table lookup/gather per lane.
4. **`opt_16lane_reg`**: Best-effort 16-lane register-only canonical SIMD Huffman: 16 blocks in 16x16-bit YMM lanes with vectorized refill where possible, register-held `limit[]` + `vpshufb` `perm[0..32]` fast path + bitmask escape for rare long codes (`len > 8` or `perm_idx >= 32`), exact 50-symbol group switches.
5. **`kernel_only` breakdown**: Each arm also reports decode-only (excluding header/table setup) and paid total (including setup + fresh memory) in both `ms` and `ns/symbol`, plus escape rate and `ratio vs shipped`.

## Frozen Kill Rule

**STOP** (do not pursue rank 11 / do not register an i9 run) if, on **either** `wikidata.bz2` **or** non-Wikidata (`docs_md.bz2` / `rust_src.bz2`) under the **32-byte branch-aligned (`JCC-32B`)** build (with fresh memory and full setup paid):
- The best exact register-only multi-block arm is **slower than `0.85x` of shipped `Scanner`** (i.e., ratio `> 0.850`), **OR**
- Its paid cost exceeds **`0.80 ns/symbol`** on Wikidata (Neon #1's own kill threshold), **OR**
- Any arm fails symbol-exactness or malformed-input parity.

An i9 workstation run is justified **only** if an exact register-only multi-block arm beats **`<= 0.85x` of shipped `Scanner`** AND **`<= 0.80 ns/symbol`** on Wikidata AND **`<= 0.90x` of shipped `Scanner`** on non-Wikidata in both default and `JCC-32B` aligned builds.
