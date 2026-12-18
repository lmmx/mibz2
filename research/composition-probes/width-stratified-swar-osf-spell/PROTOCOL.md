# Pre-Data Protocol: Width-Stratified Self-Describing `slot8` & Direct-Slice SWAR/u128 Spelling with Packed-`u16` Evacuation (`width-stratified-swar-osf-spell`)

- **Investigation:** `decoder-composition--width-stratified-swar-osf-spell`
- **Mechanism:** `width-stratified-slot8-pageor-swar-u128-packed-evac`
- **Base commit (`origin/master`):** `b3770017298f3418def43242cd04c4d6223c5206`
- **Safety invariant:** `#![forbid(unsafe_code)]` across every modified and new source file (zero `unsafe`, zero B5 obligation). Zero edits to repository `src/`, `Cargo.*`, or workstation queue files; all arms are built as isolated zero-dispatch binaries in `target/ws-osf-spell/<arm>/`.
- **Pinned corpus:** `wikidata.bz2` (`11,854,933 B`, `431` blocks, `233` Open blocks, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; decoded `209,700,196 B`, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`; `×4` = `838,800,784 B`, `1,724` blocks, LE64 fold `2207528678264994632`).

## 1. Research Question

On current production OSF (`src/open/endpoint/out_scratch_flat.rs` + `src/open/out_tail_tour.rs`), Persistent II (§249) measured final spelling including evacuation at **18.9% of total worker time** (more than 2× tour traversal at 8.8%), and Persistent III (`dec15`) measured spelling at **192 ms** alongside 205 ms induced dictionary and 109 ms chase.

Can a purely safe-Rust, zero-RSS-overhead algebraic reorganization of OSF sealing, tour page tagging, evacuation, and spelling — namely:

1. **Direct-slice zero-`cur_buf` reading (`out.split_at_mut(safe_top)`) + zero-widening packed `2×u16`-in-`u32` evacuation** (plus an ablation of dynamic free-page watermark `safe_top` advancement),
2. **Free Phase-1 `page_or[p]` bitmask certificates** (`~0.06 cycles/code` OR-reduction while writing 32-code quanta) + **SWAR 4-literal & 8-literal collective byte packing** on the unmodified `u16` tour tape,
3. **Width-stratified self-describing `slot8: Vec<u64>` dictionary** (`len ∈ 1..=7` packed with length in byte 7, halving hot dictionary footprint into 32 KiB L1d and eliminating `widths[w]` loads) + **branchless `u128` pair-coalesced spelling** (merging any two `slot8` words into a single 16-byte store, halving store count and serial `d += len` dependency chains) + optional **4 KiB dead-`edges` exact `u64` dedup** and **4-code `u128` quad coalescing**,

substantially reduce OSF spelling+evacuation and end-to-end paid decode time across `seq`, borrowed pool (`pool_t2`), `BzReader::parallel` (`bz_t2`), and fresh owned contiguous whole-output (`owned_t2`) on Wikidata `×4`, while maintaining `<= 1.00×` peak RSS, `100%` byte-exactness (including off-cycle thick-strip repeat/clamping), and `100%` malformed-input parity?

## 2. Frozen Staged Plan & Arms

### Stage 0: Structural Census & Stock Stage Attribution (Unchanged Stock OSF)
Measure on all 233 Wikidata Open blocks (separate instrumented binary, never used for timed comparisons):
- Exact stage timings of stock OSF `S`: `pass1`, `induce_elim`, `seal`, `wire`, `tour_phase1`, `spell_pre_evac`, `evac_copy`, `spell_post_evac`, `rle1_crc`.
- Exact structural distribution of tour visits (`26,567,581` visits): `len == 1`, `len ∈ 2..=7`, `len ∈ 8..=15`, `len >= 16` (`LONG`); fraction of 4-code quads that are all-literal / all-`slot8` / quad-mergeable (`l01+l23 <= 16`); fraction of 8-code octets all-literal; fraction of 256-code pages pure-literal / pure-`slot8`; exact fraction of codes evacuated under static `safe_top` vs dynamic free-page watermark; exact `slot8` count and KiB raw vs 4 KiB `u64`-deduped.

### Stage 1: Causal Ablation Screen (Wikidata ×1 / ×4, `seq` + `pool_t2`, Default Build)
Separate zero-dispatch binaries built with identical flags (`opt-level=3`, `codegen-units=1`, `lto=fat`, `pooled-division`):
- `S`: unmodified stock OSF (`b3770017298f3418def43242cd04c4d6223c5206`).
- `A1_direct_packed`: disjoint `split_at_mut(safe_top)` zero-`cur_buf` reader + packed `2×u16`-in-`u32` evacuation (plus `A1b_dyn_water` testing dynamic `live_pages` watermark advancement).
- `A2_swar_lit`: `A1` + Phase-1 `page_or` pure-literal page certificate + SWAR 4/8-literal fast path on the `u16` tape (stock `inline16`/`widths` for non-literals).
- `A3_slot8_pair`: `A2` + seal-time width stratification into `slot8: Vec<u64>` (`len 1..=7`) + `slot16: Vec<[u8; 16]>` (`len 8..=15`) + `long_spans` (`len >= 16`) + pure-`slot8` page certificate + branchless `u128` pair-coalesced spelling.
- `A4_slot8_dedup`: `A3` + exact 1-probe `u64` dedup of `slot8` in dead `edges[0..1024]` (`4 KiB`, +0 B RSS).
- `A5_quad_merge`: best of `{A3, A4}` + 4-code `u128` quad-coalescing (`l01 + l23 <= 16`) / refined hot loop (only if Stage 1 census & timings justify it).

### Stage 2: Confirmation on Winning Candidate(s) vs Stock `S`
- Dual-build confirmation: **both** `default` (baseline x86-64) **and** `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`) to guard against Intel JCC erratum / code-layout artifacts.
- Interleaved paired rounds (7 rounds, alternating order `S,C` / `C,S` per round) across:
  1. `seq` (pinned 1 CPU, Wikidata `×1` and `×4`, thread-CPU `CLOCK_THREAD_CPUTIME_ID` + wall + `VmHWM`),
  2. `pool_t2` (borrowed whole-block pool, 2 threads = 1 worker + caller, Wikidata `×4`),
  3. `bz_t2` (`BzReader::parallel_in_memory_as(2)`, Wikidata `×4`),
  4. `owned_t2` (fresh owned contiguous `Vec<u8>` via `decode_parallel` / `whole::assemble`, Wikidata `×4`),
  5. Synthetic guard corpora (`text`-like, `runs`, `random`, `periodic/off-cycle`).

## 3. Frozen Decision Rules (VM Diagnostic Scope — No i9 Claim)

- **Gate 0 (Hard Exactness & Safety Gate):** Every arm must pass 100% byte-exact parity against independent reference on Wikidata `×1`/`×4`, all synthetic edge/periodic/off-cycle/900K-stress cases, 100% malformed-input error parity (`ErrorKind` + partial bytes + fold), `cargo test --lib open::` (noting any internal-representation test explicitly), and `#![forbid(unsafe_code)]`. Any failure disqualifies the arm until fixed.
- **Stage 1 Advance:** An arm advances to Stage 2 only if it reduces spelling+evacuation CPU by `>= 10%` in Stage 1 diagnostic AND achieves paired geometric mean ratio `< 0.99` on `seq` CPU/wall with peak RSS `<= 1.01× S`.
- **Stage 2 Verdict (VM diagnostic, informing whether an i9 physical transfer is justified):**
  - **STRONG VM WIN (i9 transfer candidate):** On BOTH `default` and `JCC-32B`, paired `seq` thread-CPU ratio `<= 0.96` (95% CI upper `< 0.985`), `pool_t2` and `owned_t2` wall/CPU ratios `< 0.99`, zero guard regression `> 1.03`, and peak RSS `<= 1.005× S`.
  - **MODEST VM WIN / PARTIAL:** Consistent directional win (`0.96..0.99` on `seq`) or stage win diluted in end-to-end pool.
  - **STOP / SCOPED OBSTRUCTION:** Fails to beat `S` across both builds or regresses RSS/guards.
- **Budget:** Finite VM compute cap <= 30 minutes wall time; zero workstation i9 queue spend.
