# Dense-Front Rank/Strip Refinement Audit (`cfe-dense-front-refinement`)

**Base:** `claude/quirky-hopper-j5ap9r` at `7b5b542af55e21259bc3ed1a32a6458c2fac17c0`  
**Hold:** `explore--cfe-dense-front-refinement` (`cfe-dense-front-rank-strip-refinement`)  
**Scope:** Formal Lean 4 refinement proofs + safe Rust semantic twin + 4-corpus differential audit of `research/explorations/compressed-front-end/kern/src/dense.rs` against the shipped rank and open-block interfaces (`src/runs/ranks.rs`, `src/open.rs`, `src/open/outq.rs`).

## Verdict

**CONDITIONAL PASS (exact refinement under `runs::ranks::admits` preconditions; 4 hard standalone-API divergences found, including a real-corpus `pos256` hazard on `librustc_driver.bz2` block 149).**

- On every block admitted by `runs::ranks::admits` (and with `s < eob`), `dense` **exactly refines** `runs::ranks::try_front` across all 232/232 Wikidata, 3/3 `cargo`, and 21/21 `librustc_driver` admitted blocks (`0` mismatches), all 7 targeted boundary/counterexample unit tests (including `m = 32768 -> 65536`, `m = 65535 -> 65536` via rerun singleton, `m = 65536` immediate strip, signed `i8` rank flip `127 -> 128`, `eob = 2`, `eob = 257` `plain` fallback), and all 24/24 machine-checked Lean 4 theorems (zero `sorry`, zero warnings, zero custom axioms).
- Across **9,440 damaged copies** across the 4 corpora, once guarded by `admits`, there are **0 mismatches**, **0 unexplained `decl_alone`**, and **0 unexplained `take_alone`**: all `639` `decl_alone` cases hold out-of-alphabet symbols (`s >= eob`, `eob < 256`), and all `318` standalone `take_alone` cases fail `runs::ranks::admits`.
- **However**, standalone `Dense::front` (`kern/src/dense.rs:236`) omits four gates enforced by `runs::ranks::admits`: `!pos256.is_empty()`, `seq_is_injective`, `MIN_SHARE = 25`, and `sym_open_compact` (plus `short_of_rows` when `short == true`). Calling `Dense` without `admits` **silently accepts and misdecodes real-corpus `librustc_driver.bz2` block 149** (`eob = 257`, `pos256 = 35`) and **panics** at `dense.rs:205` (`assert!(c < self.st.chunks)`) on non-injective `seq_to_unseq`.

---

## 1. Lean 4 Formal Verification (Core Lean 4.37.1, no Mathlib)

File: [`lean/DenseFront.lean`](lean/DenseFront.lean)  
Verification output: [`lean/verify.txt`](lean/verify.txt) (exit `0`, zero errors, zero warnings, zero `sorry`)

| Theorem | What it proves | Axioms (`#print axioms`) |
|---|---|---|
| `layout_invariants` | `CHUNK + LEAD = STRIDE - 1`, `CHUNK + 16 ≤ STRIDE`, `LIMIT*(BATCH+1) < EPOCH`, `DENSE_STRIPS < NARROW_STRIPS = 21844`, `MAX_BLOCK < 2^20`, `2^22 - 1 < 2^24` | none |
| `structure_tables_exact` | Exhaustive over all `3^5 = 243` windows `(s1..s5)`: `near`/`both`/`next`/`pavgb(min(2,s5), 29)` exactly matches bzip2 RLE2 thin width `≤ 16` and sets `0` iff strip (`> 16`) | none |
| `structure_tables_exact_all` | Lift from `Fin 3` to all `Nat` symbol tuples via `symCat` | `[propext, Classical.choice, Quot.sound]` |
| `pack_compacts_in_order` | `packRow m` has length 16, packs exact `(2k, 2k+1)` pairs for set bits of `m` in strictly increasing order, pads remainder with `0x80` | `[propext, Classical.choice, Quot.sound]` |
| `wideByte_shallow` | For `rank < 32` and `w ≤ 16`, `vpmaddubsw(pair & 0xE0FF, 0x0101)` low byte equals `w` | `[propext, Classical.choice, Quot.sound]` |
| `wideByte_deep_bounds` | For `32 ≤ rank < 256` and `w ≤ 16`, `wideByte` lies in `[32, 240]` (nonzero even when `w = 0`) | `[propext, Classical.choice, Quot.sound]` |
| `append_shallow_cursor_exact` | For `id < 1024`, `place ≤ 1008`, `w ≤ 16`: 16-rank store fits inside chunk (`place + 16 ≤ 1024`), `jc` + `add 256` + `test 768` exits iff `place + w > 1008`, and otherwise yields exact cursor `c + w` in chunk `id` | `[propext, Classical.choice, Quot.sound]` |
| `append_deep_slot32_always_exits` | Sentinel `slots[32] = 1023` always sets carry and clears bits 8..9 (`& 768 = 0`) for every deep rank `32..255`, including deep strips (`w = 0`) | `[propext, Classical.choice, Quot.sound]` |
| `simd_p_refines_mtf` | Universal proof for all `pVal < 32`, `rank < 256`: signed `vpcmpgtb` + negative-byte correction (`rank ≥ 128`) refines exact MTF update | `[propext, Classical.choice, Quot.sound]` |
| `refPLane_bijection_fin32` | `refPLane · rank` preserves `{0..31}` and is injective on `Fin 32` (unique slot match invariant) | `[propext, Classical.choice, Quot.sound]` |
| `strip_width_formula` | `1 + sum_{j<k} (1 + d_j) 2^j = 2^k + runbMask ds` | `[propext, Classical.choice, Quot.sound]` |
| `strip_width_eq_or` | `1 + rle2Extra ds = (1 <<< k) \|\|\| runbMask ds` (exact match to `strip!` at `dense.rs:1082`) | `[propext, Classical.choice, Quot.sound]` |
| `strip_width_fits_24bits` | For `k ≤ 21`, width `< 2^24` (fits strip record packing `w << 8 \| a`) | `[propext, Classical.choice, Quot.sound]` |
| `strip_k_gt_21_exceeds_max_block` | For `k ≥ 22`, width `> 900_000` (so `k > 21` reject is exact) | `[propext, Classical.choice, Quot.sound]` |
| `strip_lift_exact` | For any batch with `0 ≤ m1 - m < 65536` (dense uses `≤ 32768`, rerun `≤ 32753`), `m_s ∈ [m, m1]`, `m1 + rows_s ≤ 900_000`, `stripRawFrom` + `lift` recovers exact `m_s + rows_s` (covers `m = 0, 65535, 65536`, `m_s = 65536`, `m1 = 65536`) | `[propext, Classical.choice, Quot.sound]` |
| `cutWalk_spec` | Backward walk in `cut` reduces `over` by exact `sum_w` without underflowing any byte queue length | `[propext, Classical.choice, Quot.sound]` |
| `cutWalk_drops_exact_total` | When `over ≤ sum_w`, backward walk finishes with `over' = 0` | `[propext, Classical.choice, Quot.sound]` |
| `denseClass_eq_shippedCapClass` | `dense.rs:262` `class(r)` matches `OpenCells::cap` (`src/open.rs:2408`) identically for all `0 < n ≤ 900_000`, `p < n` | `[propext, Classical.choice, Quot.sound]` |
| `denseClass_monotone` | `r1 ≤ r2 → denseClass r1 n ≤ denseClass r2 n` | `[propext, Classical.choice, Quot.sound]` |
| `denseClass_sandwich` | Fast-path justification: `class(lo) = class(hi) → class(r) = class(lo)` | `[propext, Classical.choice, Quot.sound]` |
| `more_records_sound` | `extraRecords ws ≤ (n - m + 1) / 127` for all positive strip lists summing to `≤ n - m + 1` | `[propext, Classical.choice, Quot.sound]` |
| `many_implies_over_narrow_and_dense` | `strips > NARROW_STRIPS + 4` implies `counted > NARROW_STRIPS` and `counted > DENSE_STRIPS`, even with split/opening/last strips | `[propext, Classical.choice, Quot.sound]` |
| `outq_epoch_roundtrip` | `((r / EPOCH) * EPOCH) \|\|\| (r % EPOCH) = r` for all `r` | `[propext, Classical.choice, Quot.sound]` |
| `undo_by_exact` | Forward `enter` updates + reverse `undone` replay in `back` restores exact `s.by`, even under repeated entry of the same byte | `[propext, Quot.sound]` |

Note on `id` bound: `append_shallow_cursor_exact` requires `id < CHUNKS = 1024` (more generally `id < 2^22` so the `u32` cursor does not wrap). `dense.rs:47` enforces `CHUNKS = 1024`.

---

## 2. Rust Semantic Twin & Targeted Counterexamples

Crate: [`rust/`](rust/) (`#![forbid(unsafe_code)]`, isolated `CARGO_TARGET_DIR=target/cfe-twin`)  
Test output: [`rust/test_output.txt`](rust/test_output.txt) (**7 passed; 0 failed**)

Tests cover:
1. `exhaustive_structure_tables_and_pack_and_p` — brute-force checks `simd_width` (`4^5 = 1024` windows), `pack_row` (all 256 masks), `simd_p_lane` (`32 × 256 = 8192` pairs), and slot-32 `wide_byte` carry/exit (`224 × 17` pairs).
2. `exhaustive_cap_class_equivalence` — verifies `dense_class` == `shipped_cap_class` across boundary values of `n` and `r`.
3. `boundary_epoch_32768_65535_65536_and_rerun_singleton` — verifies `Shipped == Dense == Dense::plainly() == Twin` on:
   - Case A: `m` crossing `32768 -> 65536` inside one batch, strip at `m = 65536`, `p ∈ {0, 65535, 65536, 65555, 65575, 65576}`.
   - Case B: `m = 65535` at batch boundary, strip at row `65535`, rerun singleton pushes `m1` to `65536`, `p ∈ {65534, 65535, 65536, 65584, 65585}`.
   - Case C: `m = 65536` at start of batch with immediate strip at literal 0 (exercises `last = (65536 & 0xFFFF).wrapping_sub(1) = 0xFFFF_FFFF` wrapping math).
   - Case D: `m = 65535 -> 65537` inside one thin run of 2 (so `r = 0`), followed immediately by a strip.
4. `boundary_deep_ranks_and_strips_and_chunk_ends` — exercises every rank boundary `31, 32, 33, 127, 128, 254` with both thin runs and strips.
5. `boundary_opening_strip_and_small_alphabets` — 1-byte alphabet (`eob = 2`) and opening strip split at `p ∈ {0, 1, 15, 16, 17, 199, 200}`.
6. `boundary_plain_fallback_small_max_len_eob_257` — triggers `in_out = 256 < bytes + 1 = 257` fallback from `Dense::front` into `Dense::plain`.
7. `admission_divergence_counterexamples` — concrete executable proofs of 4 standalone divergences:
   - **`MIN_SHARE = 25`:** 4000 alternating runs of width 50 (`n = 200_000`, `max_len = 900_000`, `r/n = 0.02` class 1): `Shipped` declines, standalone `Dense` accepts.
   - **`sym_open_compact` (class 1!):** 750 width-8 runs (`[lit, 0, 0, 0]`, 4 syms) + 251 width-16 runs (`[lit, 0, 0, 0, 0]`, 5 syms) → `n = max_len = 10_016`, `runs = 1001` (`r/n = 0.09994 < 0.10`, class 1), `literals = 1001` (`9.99% ≤ 16%`), `syms = 4255` (`42.48% ≥ 32%`): `Shipped` declines via `sym_open_compact`, standalone `Dense` accepts.
   - **Out-of-alphabet symbol (`s >= eob`, `eob < 256`):** 50 width-16 runs (`eob = 4`) with `bytes[40] = 5`: `Shipped` accepts (reads unused `seq_to_unseq` tail), `Dense` declines.
   - **Non-injective `seq_to_unseq`:** `seq[1] = seq[0]` with alternating runs of bytes 0 and 1: `Shipped` declines via `admits`, standalone `Dense::front` returns `true` and then `Dense::canon()` **panics** at `kern/src/dense.rs:205` (`assert!(c < self.st.chunks)`).

---

## 3. Real-Corpus Audit Across All 4 Pinned Corpora

Output: [`rust/corpus_audit.txt`](rust/corpus_audit.txt)  
SHA-256 verified:
- `wikidata.bz2`: `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`
- `cargo.bz2`: `e7cc11aaa309ad6ee43e5b09ece01bdc10fec820b8fb1ea3b39ff04ab6e6dd13`
- `librustc_driver.bz2`: `07e1b194a79ee987c5dfb4dd261b74b3c71ea2d93cb9ec00f11ceafef320343d`
- `text.bz2`: `5715bd3bee93b39b2b4f0a9046869a1ea5cfab33158e14f29ee1663b50389191`

| Corpus | Blocks | Shipped | Dense | Twin | Refused both | Decl alone | Take alone | Mism | Mean lit | Mean deep | Mean strips | Split `p` / rerun | Epoch cross | Class ambig | Chunks: dense / outq (Δ mean, max) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `wikidata` | 431 | 232 | 232 | 232 | 199 | 0 | 0 | **0** | 64,489.8 | 985.6 | 3,251.9 | 7 / 7 | 285 | 5 | 175.85 / 172.66 (**+3.19**, +6.38 KiB; max +7 / +14 KiB) |
| `cargo` | 39 | 3 | 3 | 3 | 36 | 0 | 0 | **0** | 74,013.3 | 3,896.0 | 6,084.3 | 0 / 0 | 6 | 0 | 206.67 / 205.00 (**+1.67**, +3.33 KiB; max +2 / +4 KiB) |
| `librustc_driver` | 170 | 21 | **22** | 21 | 148 | 0 | **1** | **0** | 68,381.7 | 3,214.9 | 5,257.9 | 0 / 0 | 42 | 0 | 201.41 / 200.45 (**+0.95**, +1.91 KiB; max +1 / +2 KiB) |
| `text` | 35 | 0 | 0 | 0 | 35 | 0 | 0 | **0** | — | — | — | — | — | — | — |

**Key real-corpus finding:**  
`librustc_driver.bz2` **block 149**:
```
syms=185918 max_len=900000 n=899981 m=211547 runs=99896 eob=257 pos256=35 admits=false
```
`Shipped` and `Twin` refuse block 149 because `pos256 = 35` (`src/runs/ranks.rs:73`). Standalone `Dense::front` **does not check `pos256.is_empty()`**, so it accepts the block and treats the 35 stand-in bytes as literal `0`/`255`. In `wire.py`, `dense::wired` is gated by `runs::ranks::admits`, so `wire.py` is safe; any future join path that bypasses `admits` would **silently corrupt block 149**.

**Damaged-copy audit across all 4 corpora** (`9,440` mutated copies across 6 modes: valid symbol flip, out-of-alphabet injection, literal→RUNA/RUNB, `orig_ptr` edge/OOB, tail truncation, `seq_to_unseq` swap/duplicate):

| Corpus | Same | Refused both | Decl (OOA) | Decl (other) | Take (`!admits`) | Take (other) | Mism |
|---|---:|---:|---:|---:|---:|---:|---:|
| `wikidata` | 2,351 | 3,630 | 608 | **0** | 307 | **0** | **0** |
| `cargo` | 38 | 578 | 6 | **0** | 2 | **0** | **0** |
| `librustc_driver` | 131 | 1,195 | 25 | **0** | 9 | **0** | **0** |
| `text` | 0 | 560 | 0 | **0** | 0 | **0** | **0** |

**Every single** `decl_alone` across all corpora is an out-of-alphabet symbol (`s >= eob`, `eob < 256`), and **every single** `take_alone` is a violation of `runs::ranks::admits`.

**Cost/model cross-check:**
- On Wikidata, `dense` uses **+3.19 chunks (+6.38 KiB/block)** on average over `OutQ16` (max **+7 chunks / +14 KiB**), matching `kern/README.md`'s reported `175.8 vs 172.7` independently and leaving ~6 KiB less flat tape tail after the queues.
- Note that `dense` hits the `class_ambig` cold path (`more_records()`) on only **5 of 232** Wikidata blocks (`2.2%`) and **0 of 24** admitted binary blocks — confirming the Lean-proved `denseClass_sandwich` fast path eliminates `more_records()` on `97.8%` of Wikidata blocks.
- `split_strip_at_p` / batch rerun triggers on **7 of 232** Wikidata blocks (`3.0%`) and **0 of 24** binary blocks; `max_run_digits` stays `≤ 14` (well below the `21` cap).
- Deep ranks (`≥ 32`) average **985.6/block** on Wikidata vs **3,214.9** on `librustc_driver` and **3,896.0** on `cargo` (3.3–4.0× higher), independently explaining why `F-dense-front.result.md` found worse ratios on binaries (`0.63–0.68` vs `0.52–0.59` on Wikidata).

---

## 4. Concrete Integration & B5 Safety Recommendations for the Join (`J-join.md`)

1. **Mandatory entry gate before `Dense::front`:** Keep `runs::ranks::admits` (especially `!b.syms.pos256.is_empty()` and `seq_is_injective(&b.seq_to_unseq, b.eob)`) as a hard gate before calling `Dense`, or fold those two checks directly into `Dense::attempt` (cheap `O(256)` / `O(1)` check) so standalone callers cannot silently corrupt `librustc_driver` block 149 or panic on non-injective `seq_to_unseq`.
2. **Error/fallback order with `J-join.md`:** On any `Dense` refusal (including late refusal after a whole pass, `failed` on rerun, or `s >= eob`), falling back to `Shipped` preserves exact errors and error order because `Shipped` is strictly more permissive only on `s >= eob` (which the Huffman stage cannot emit for sound blocks) and identical on all `admits`-passing valid blocks.
3. **Aliasing & provenance for B5:** `dense.rs` mixes raw pointer access (`st: *mut State`) with short-lived `&mut State` references (e.g., `begin`, `save`, `back`, `lengths`). Before landing in production `src/`, derive all pointers from a single `NonNull<State>` / `UnsafeCell<State>` allocation without creating overlapping `&mut State` references, and keep the compile-time asserts (`CHUNK + LEAD == STRIDE - 1`, `CHUNK + 16 <= STRIDE`, `LIMIT * (BATCH + 1) < 1 << 16`, `TURN <= 32`) plus add a `const { assert!(CHUNKS <= (1 << 22)) }` and `const { assert!(PRE + BATCH + 64 >= PRE + BATCH + 1 + 2 * TURN) }` check.
4. **Chunk reservation (`+3.19` chunks / `+6.38 KiB/block`):** Downstream flat-tape sizing must account for `dense`'s upfront chunk reservation (up to `+7` chunks on Wikidata) and empty chunk 0.
5. **`short_of_rows` parity:** If the joined decoder serves streaming callers passing `short = true`, either run the shipped bitmap check or retain `short_of_rows` for those callers so trailing short blocks are declined early instead of paying a full pass.
6. **Non-x86 / feature-flag guard:** Ensure `dense` stays gated on `avx2 + bmi1 + bmi2 + lzcnt + popcnt`, matching `Dense::front` (`kern/src/dense.rs:187-191`) — note `runs::ranks::admits` checks `avx2 + bmi2 + lzcnt + popcnt` without explicitly checking `bmi1` (`blsr` at `dense.rs:1128` requires BMI1!). Add `is_x86_feature_detected!("bmi1")` to `admits` or the join guard.

---

## 5. Reproduction

```bash
# Lean 4 verification (pure core 4.37.1, no Mathlib)
/home/antigravity/.elan/bin/lean research/explorations/cfe-dense-front-refinement/lean/DenseFront.lean

# Shipped snapshot + isolated Rust twin tests + 4-corpus audit
python3 research/explorations/compressed-front-end/shipped/make.py HEAD target/cfe-shipped/head
export CARGO_TARGET_DIR=$PWD/target/cfe-twin
cargo test --manifest-path research/explorations/cfe-dense-front-refinement/rust/Cargo.toml
cargo run --release --manifest-path research/explorations/cfe-dense-front-refinement/rust/Cargo.toml -- /home/antigravity/shared-corpora
```
