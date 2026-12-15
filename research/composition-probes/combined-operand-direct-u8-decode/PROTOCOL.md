# Frozen Pre-Data Protocol: Direct-Compiled Combined Count-and-Spelling Operand (`combined-operand-direct-u8-decode`)

- **Investigation:** `decoder-composition--combined-operand-direct-u8-decode`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanism:** `fixed-window-combined-operand-direct-u8`
- **Base pin (`origin/master`):** `b3770017298f3418def43242cd04c4d6223c5206` (includes production `u8` `SymBuf` handover `#3399`)
- **Draws on:**
  - `45939f64a08db583b0d6ca61c4124495ac0c28cc:research/synthesis/operands/README.md` (Persistent I combined count-and-spelling operand)
  - `research/foundations/tile/README.md` (Persistent II 7-bit fixed-address PSHUFB scanner)
  - `research/composition-probes/tile-mask-through-worker/README.md` (`#3167` paid receiver negative)
  - `research/composition-probes/fused-huff-rle2-mtf-acquisition/README.md` (`#3197` Callgrind instruction & L1d ceiling)
  - `src/huff.rs`, `src/block.rs` (production `B=10 K<=3` `SymBuf` scanner)
- **Host / Evidence Boundary:** Local 2-vCPU Intel Xeon @ 2.30 GHz Linux VM (`AVX2`, `SSSE3`, `BMI1`, `BMI2`, `POPCNT`, `32 KiB` L1d, `256 KiB` L2, `45 MiB` L3), `rustc 1.99.1`, Valgrind Callgrind (`D1=32 KiB, 8-way`, `I1=32 KiB, 8-way`, `LL=16 MiB, 16-way`, `--branch-sim=yes`), `objdump`. All timings are local VM diagnostics, **not** physical i9-10900K adoption evidence. Zero edits to repository production `src/`, root `Cargo.toml`, or `bench/workstation-queue.txt`.
- **Budget:** <= 1.5 active hours on local VM compute; zero workstation queue spend.

---

## 1. Research Question & Core Construction

Persistent II's fixed-address 7-bit PSHUFB scanner broke the serial bit-shift address dependency of Huffman decoding (`0.517x` stock scanner cost), but `#3167` lost `+7.4%` end-to-end because recovering symbols from boundary masks cost `~2.4 ns/word` (more than stock `Huff::decode_run`). Persistent I (`45939f64:research/synthesis/operands/`) proved that a single byte token from a second 16-byte lookup can simultaneously encode symbol count and—together with the entering 7-bit state—directly spell every ordinary symbol in the window, passing 9.2M exact checks. However, Persistent I's prototype used an expensive scalar/map compiler, an 11.1M-node branch-and-bound Pareto bank search, 8-aligned count rounding (`population()`), and a 30.58 MB intermediate receipt stream.

**Core inventions tested here:**
1. **Inline direct `SymBuf` (`u8` + sparse `pos256`) emission inside the 8-tile loop:** eliminates the 30.58 MB receipt stream, eliminates `population()` AVX2 counting (`n = ck - start_ck` is free), eliminates 8-aligned count-pool rounding (slashing token demand so a single 2 KiB `[u64; 256]` bank suffices on 100% of books with low escapes), and treats `sym == 256` alongside `EOB` as an escape so every ordinary dictionary symbol is strictly `u8`.
2. **Zero-search canonical prefix-DFS direct compiler:** builds the pruned canonical tree (`<= 257` stack nodes), deduplicates unlabelled subtree shapes in O(1) without heap maps, computes `tail[1..2^W]` from root, populates the single 2 KiB bank (`<= 256` `u64` stores), and fills `next` + `give` by prefix-subtree DFS in microseconds—with automatic ceiling lowering (`H`) and exact stock `Huff` fallback for synthetic/pathological or runt books.
3. **Table-footprint & Port-5 co-design across window widths (`W = 6, 7`) and overlap (`ov1` vs `noov`):** tests whether dropping the 1-bit overlap (`global <= 16`) or using `W = 6` (`tab` 2–4 KiB/book, fitting 6 books inside 32 KiB L1d) and moving `give` off Port 5 (`scalar_give`) beats both stock `Huff::decode_run` and 8 KiB `W=7 ov1`.

---

## 2. Frozen Attempt 1 Arms & Controls

- **`S0_stock_u8` (control):** Exact production `src/huff.rs` + `src/block.rs` compact `SymBuf` (`B=10 K<=3`, BMI2, `PAIR_GATE_SEL = 64`, `TRIPLE_GATE_SEL = 1024`), matched in the same binary and verified bit-identical to `mibz2::block::read_item`.
- **`C1_w7_ov1_pshufb`:** `W=7`, 1-bit overlap (`256 x 32 B = 8 KiB` `tab` + `2 KiB` single bank), `vpshufb` for both `next` and `give`, inline `SymBuf` emission, runt/non-fitting fallback to `S0`.
- **`C2_w7_ov1_scalar_give`:** Same tables as `C1`, using `vpshufb` strictly for the 1-cycle `next` state recurrence and scalar `give[k][s & 15]` off the critical path (eliminates Port-5 shuffle contention and `pack()`).
- **`C3_w7_noov`:** `W=7`, 0-bit overlap (`128 x 32 B = 4 KiB` `tab` + `2 KiB` single bank), scalar `give` + `vpshufb` `next`, zero prev-bit extraction, `2x` faster build.
- **`C4_w6_ov1`:** `W=6`, 1-bit overlap (`128 x 32 B = 4 KiB` `tab` + `<= 2 KiB` single bank, 48-bit / 6-byte groups), inline `SymBuf` emission.
- **`C5_w6_noov`:** `W=6`, 0-bit overlap (`64 x 32 B = 2 KiB` `tab` + `<= 2 KiB` single bank = `<= 4 KiB/book`, all 6 books fit inside `32 KiB` L1d), inline `SymBuf` emission.

---

## 3. Corpora & Verification Gate (Rule 0)

- **Primary corpus:** Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, `209,700,196 B` raw, `24,978,868` symbols) and `wikidata_x4.bz2` (`838,800,784 B` raw, 1,724 blocks).
- **Guard corpora (`ab gen --scale 4`):** `text.bz2`, `runs.bz2`, `records.bz2`, `random.bz2`, `pattern.bz2`, `onebyte.bz2`.
- **Synthetic & malformed suite:**
  - Persistent I's 88-symbol 307-token synthetic counterexample (`depths 1..9: [0,3,0,0,0,3,0,22,60]`, EOB length 8), verifying automatic ceiling reduction / fallback and symbol-exact decode on a synthetic bitstream.
  - Malformed streams (empty, bad magic, truncated mid-header/mid-payload, oversubscribed/incomplete Huffman tree, selector overrun, bad `orig_ptr`, bad block/stream CRC, randomised bit), verifying exact `mibz2::ErrorKind` parity.
- **Rule 0 (Mandatory):** 0 mismatches in `SymBuf` (`bytes`, `pos256`, final `bit_pos`) across all 7 corpora, 0 end-to-end SHA-256/CRC mismatches, 100% synthetic & malformed parity, and `0` `vzeroupper` instructions inside hot decode loops (`objdump -dC`).

---

## 4. Frozen Decision Rules

- **Rule 1 (Paid Single-Thread Scan Gate):** On full `wikidata.bz2` (and `wikidata_x4.bz2`), the winning fully paid combined-operand arm (charging header parsing, table compilation, execution, escapes, and fallback) achieves median paired CPU ratio **`<= 0.850x`** vs matched `S0_stock_u8` (`>= 9/11` wins in both `BASE` and `JCC-32B` builds), with no guard corpus regressing `> 1.030x` vs `S0_stock_u8`.
- **Rule 2 (Paid Whole-Decoder Composition Gate):** When wired into the real consumer (`SymBuf` -> production `decode_block` / `decode_parallel` equivalent), the winning arm delivers a reproducible net whole-decode improvement on `wikidata_x4.bz2` without regressing guard corpora or peak RSS (`<= 1.05x`).
- **Iteration / Rescue Rule:** If Attempt 1 fails Rule 1, diagnose exact cycle/instruction/cache/branch attribution via Valgrind Callgrind + `objdump -dC`. If an identifiable implementation or structural cost conceals a credible path, freeze an append-only **Attempt 2 Rescue** section below *before* timing it. Otherwise record an honest **SCOPED STOP** with full attribution.

---

## 5. Append-Only Attempt 2 Rescue (Frozen Before Timing)

### 5.1 Attempt 1 Diagnosis (`84f8fd37c`, VM Diagnostic)
Attempt 1 passed all Rule 0 gates (`27.7M` exhaustive self-checks, 7-corpus `SymBuf` + byte-exact CRC parity, 88-symbol 307-token synthetic counterexample, 10 malformed cases), but failed Rule 1 (`C1_w7_ov1_pshufb`: `1.669x` `wikidata`, `1.536x` `text`, `9.45x` `records`). Deterministic Callgrind (`text.bz2`) and `objdump -dC` pinpointed four exact, separable costs:
1. **344-byte stack frame & register spills in `decode_run_x86`:** computing all 8 `(k, s, t)` before emitting plus 6 `vzeroupper`s around cold calls inflated `decode_run_x86` to `220M+ Ir`, `52M Dr`, and `29.5M Dw` (`~2.0x` `S0` `Ir`, `3.6x` `Dr`, `2.8x` `Dw`).
2. **Split `next`/`give` arrays (`10.5 KiB/book` = `63 KiB > 32 KiB` L1d):** `D1mr` jumped `17.5x` (`4.42M` vs `252k` on `text.bz2`).
3. **Redundant `h`-search & scattered compiler writes (`build_from_lens`):** `32.7 ms` on `wikidata` (`5.0x` `S0`'s `6.5 ms`, `36M Ir` on `text.bz2`) from sweeping `h = max_l..min_l` (~7 wasted passes/book) and zeroing 520-entry arrays per trial.
4. **Unfiltered uniform/high-escape books:** uniform 8-bit `records` dropped to `H=7` (`78.1%` escapes -> `9.45x`); `runs` had `25.4%` escapes (`4.39x`).

### 5.2 Attempt 2 Rescue Construction (Same Frozen Rules 0, 1, 2)
1. **Zero-call, zero-spill leaf hot loop (`decode_groups_leaf`):** hoist `Patches::flush`, `decode_escape`, and `recover_bit_pos` strictly outside the inner loop (`0 vzeroupper` in hot loop); emit each tile immediately and speculatively inside the 8-tile unroll (rewinding `ck = start_ck` on rare escape/cut) so zero `k`/`ents`/`toks`/`nxts` arrays stay live across tiles.
2. **Interleaved 32-byte `Row { next: [u8; 16], give: [u8; 16] }`:** places `next[k]` and `give[k]` on the same 64-byte cache line and keeps `rows`, `bank`, `low`, `perm` at constant offsets from one base pointer.
3. **Fast direct compiler + Kraft escape-mass gate + per-book selector gate:** probe `H` starting at `max_l.min(12)` (step up if it fits, else down), compact active-class counting, fast single-`u64` `decode_escape`, gate operand activation on Kraft escape mass `<= 2.0%` (`esc_mass <= 20_972` of `2^20`) and `book_sels[g] >= BOOK_GATE` (routing uniform/high-escape/rare books straight to stock `Huff` in `< 0.5 us`).
4. **Attempt 2 Arms:**
   - `R1_w7_ov1_leaf`: `W=7, OV=true`, interleaved `Row[256]`, zero-spill speculative leaf, fast compiler + escape-mass gate.
   - `R2_w6_ov1_leaf`: `W=6, OV=true`, interleaved `Row[128]` (`4 KiB` + `<= 2 KiB` bank -> `~31 KiB` for 6 books <= 32 KiB L1d), zero-spill speculative leaf, fast compiler + escape-mass gate.
   - `R3_w7_ov1_leaf_bank16` (ablation/diagnostic if needed) or `R0_w7_scan_only` (non-spelling diagnostic to separate recurrence cost from spelling cost).

