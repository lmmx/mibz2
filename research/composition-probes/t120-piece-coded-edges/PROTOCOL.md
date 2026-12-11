# Frozen Protocol: T120 Piece-Coded Edges Container Screen (LIMIT 16)

- **Claim:** `decoder-composition--t120-piece-coded-edges`
- **Mechanism:** `piece-coded-edges-limit16-screen`
- **Evidence pin:** `origin/master` `47553aa9766e86a82f75856a2488b28165e0ffe0`
- **Specification sources:**
  - `docs/journal/2026-12-08-routing-and-spelling/README.md` (lines 4837, 4855, 4881, 4900, 4914)
  - `docs/journal/2026-12-08-exchange/2026-12-10-leap-claude.md` (§D1)
  - `docs/journal/2026-12-08-exchange/2026-12-10-delimiter-claude.md` (§4–§5)
  - `docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/leap/README.md` (§56)
  - `docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/header7_ir.cpp`
  - Reference comparisons: PR #3011 (`58ae5358b20d`, direct seven-edge shared header) and PR #3012 (`bec7c5c4c59d`, T124 2+1 paid route-joining sweep)

## 1. Question

At shipped `LIMIT 16` (`r.len <= 16`, unchanged retained set, unchanged dictionary/codes, 16 anchors, 4 lanes):

1. What are the exact Callgrind instruction counts (`Ir`) — split into **formation** (`Ir` per retained entry against #3011's `59`) and **four-lane walk** (`Ir` per visit) — and **256 KiB, 4-way L2 misses** (`DLmr` read misses and `DLmr + DLmw` total data misses, plus a matched cold-per-block named-stream 256 KiB LRU fill model) for:
   - `plain`: shipped 32-bit Open edge table (`header7_ir.cpp`'s `kernel<0>`)
   - `header7`: `header7_ir.cpp` (`G=7`, 16-byte groups + 32-bit escapes)
   - `piece_sep`: 4-byte piece records `(f - x, code)` in a separate buffer + separate 64-row `uint64_t bits[]` and `uint32_t count[]` (12 B / 64 rows)
   - `piece_ip`: 4-byte piece records compacted **in-place** into `edge[0..P-1]` (since `p <= x`) + separate 64-row `bits[]` and `count[]`
   - `piece_interleaved`: 4-byte piece records compacted in-place + interleaved 16-byte `{ uint64_t bits; uint32_t count; uint32_t pad; }` rank index (1 cache line per lookup)
   - `piece_h7`: combined **piece × header7** with fused single-pass formation over `edge[0..m-1]` (stack-buffering 7 consecutive piece records into 16-byte `header7` groups + 32-bit escapes, zero intermediate piece array) + 64-row rank index
2. Do `piece` or `piece × header7` pass the **128 Ir per avoided 256 KiB fill** container bar when **both formation and walk** are charged?
3. How do `piece` and `piece × header7` compare with — and structurally/cache-wise overlap with — T124's 2+1 sweep (PR #3012 / `SWEEP.md`)?

## 2. Exact Semantic Contract

Every piece-coded arm obeys all three rules from `delimiter-claude.md` §4 and `leap/README.md` §56:

1. **Source-row bit-31 tag rule:** bit 31 (`TAG = 1u << 31`) belongs to the source row `x`.
2. **Singleton anchor cut-out:** every anchor (`bar[x] >= 0`) is cut immediately before and after, so it forms its own singleton piece; predecessors of anchors (`bar[f[x]] >= 0`, `bar[x] < 0`) may share a piece with their neighbour. Join condition from wired `edge[0..m-1]`:
   ```cpp
   bool join = (e == prev + 1) && ((e & mask) != 0) && !((e | prev) & TAG);
   ```
   (The `(e & mask) != 0` guard prevents false merges when `m == 2^bits` and `prev & mask == mask` wraps into `code`.)
3. **Modulo-`2^bits` displacement masking:** store `rec[p] = (e & ~mask) | ((e - W32(x)) & mask)`. Reconstruct the successor at visit rank `x` via `succ = (W32(x) + r) & mask` before adjoining `code` (`r >> bits`) and `TAG` (`r & TAG`).
4. **64-row rank index:** bit `x` in `bits[x >> 6]` is `1` iff `x > 0` starts a new piece (`!join`); bit `0` is always `0`. `count[0] = 0`; for `w >= 1`, `count[w] = p - 1` (the piece index of row `64*w - 1`). Lookup:
   ```cpp
   uint32_t p = count[x >> 6] + __builtin_popcountll(bits[x >> 6] << (~x & 63));
   ```
5. **Combined `piece × header7`:** groups of `G = 7` piece records packed into 8 × `uint16_t` (slot `7` = modal high 16 bits of untagged records in the group; bit 15 = escape to 32-bit `esc[]`, preserving `TAG` on anchors). Physical slot from piece index `p` without hardware division: `g = uint32_t((uint64_t(p) * 0x92492493ULL) >> 34)`, `y = p + g`, header at `y | 7`. Clean fallback guard if `esc.size() == 0x8000`.

## 3. Corpora and Inputs

- **Primary (233 blocks):** All 12 Wikidata windows (`w00.bin`..`w11.bin`, `origin/bench-data` `a0692452b67e`, verified against `docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/leap/windows.sha256`), filtering `n >= 65536` (`233` blocks, `26,567,581` retained visits), matching `header7_ir.cpp`, `cliff.cpp`, and `SWEEP.md`.
- **Direct #3011/#3012 slice (6 admitted blocks):** Large block indices `{0, 2, 85, 143, 207, 210}` from the same 233 Wikidata blocks (verified byte-exact against `origin/data/admitted-bwt` `41c03a5b22d6`, `895,391` retained visits, `5,399,938` decoded bytes).

## 4. Exactness, Safety, and Verification Gates

1. Bit-exact edge reconstruction assertion on every row `0 <= x < m` of every block for every arm (`reconstruct(x) == edge[x]`).
2. Byte-exact output verification on all 16 anchor segments AND assembled block text against dense-Ψ `g.text` on all 233 blocks.
3. Exact bzip2 RLE1-decoded CRC-32 verification matching the block header CRC `c.crc` on all 233 blocks and matching #3011/#3012 on the 6 admitted blocks.
4. Boundary/seam stress suite under GCC ASan + UBSan (`-fsanitize=address,undefined`):
   - shifted anchors (`-4..+4`), adjacent anchors (`a` and `a+1`), anchor at row `0`, anchor at row `m - 1`, anchors at 64-row word boundaries `63` and `64`;
   - exact `m == 2^bits` synthetic boundary (`f[x-1] == mask`, `f[x] == 0`, `code[x] == code[x-1] + 1`);
   - forced `piece_h7` escape-capacity overflow returning `false` cleanly.

## 5. Measurement Contract

- **Compiler:** `g++ 13.3` with `-O3 -march=x86-64-v3` (matching `header7_results.txt`).
- **Profiler:** Valgrind/Callgrind `3.22.0` with `--cache-sim=yes --D1=32768,8,64 --LL=262144,4,64` (256 KiB, 4-way, 64 B line).
- **Separate AND combined accounting:**
  - Toggle-collected **walk-only** (`kernel_*`) for direct apples-to-apples comparison with `header7_results.txt`.
  - Toggle-collected **formation-only** (`form_*`) for exact formation `Ir` per retained entry (against #3011's `59`).
  - Toggle-collected **combined formation + walk** (`run_*`, executing formation directly before walk on the same block) to capture true formation-to-walk L2 cache effects and total `Ir`, total `DLmr` (256 KiB LL read misses), and total `DLmr + DLmw` (256 KiB LL read + write misses).
- **Named-stream 256 KiB 4-way LRU fill model (cold per block):**
  - Charges formation reads/writes + walk edge/rank/escape/word/output fills for `plain`, `header7`, `piece_sep`, `piece_ip`, `piece_interleaved`, `piece_h7`, and exact T124 `2+1` sweep (`valleys.cpp` algorithm, verified to reproduce `10,743,414` packets on 233 blocks and `362,977` on 6 blocks), plus structural overlap counts between T120 pieces and T124 packets.
- **Explicit exclusions (reported, not hidden):** Upstream BWT parsing, endpoint induction, dictionary building, OutQ16 queue production/consumption (common to plain Open and all piece arms), slab assembly / RLE1 / CRC, and heap allocation syscalls. No elapsed wall-time claim, no Rust M2 production port, and no i9 hardware run.

## 6. Frozen Decision Rule

Let `ΔIr_total = Ir_total(cand) - Ir_total(plain)` (charging formation + walk) and `ΔMiss = Miss_256K(plain) - Miss_256K(cand)` (reported on Callgrind `DLmr`, Callgrind `DLmr + DLmw`, and cold-per-block named-stream LRU total fills):

- **PASS (keep queued behind T116's physical i9 `a`):** Exactness and ASan/UBSan pass 100%, `ΔMiss > 0` on both Callgrind total LL misses and named-stream LRU total fills, AND `ΔIr_total / ΔMiss <= 128` on the primary 233-block Callgrind metric (with implied break-even `a` reported for both read-only and read+write fills, and separately for `piece` and `piece × header7`).
- **STOP (close before Rust M2 port / hardware timing):** Neither `piece` nor `piece × header7` clears `<= 128` total `Ir` per avoided 256 KiB fill (or fails to reduce net 256 KiB fills once formation is charged).

## 7. Finite Budget

Single container screen (~45 minutes wall time): C++ kernel + Callgrind (233 blocks + 6 admitted blocks) + named-stream LRU / T124 overlap audit + ASan/UBSan stress suite.
