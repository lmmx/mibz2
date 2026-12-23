# Pass 1 `out.resize(n + INLINE, 0)` & Hot-Path Zero-Fill Audit

**Date:** 20 December 2026  
**Baseline commit:** `bb7417c9ddf059f56614563561a107a48c794277` (`origin/master`, after `#3838`)  
**Features audited:** `par-fused,worker-kernel-stack,retained-ranks` (`#3812` parent stack) + default routes  
**Corpus:** Open Wikidata (`wikidata.bz2`, 431 blocks / 233 Open, 209,700,196 B, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; `wikidata-x4.bz2`, 838,800,784 B)  
**Verdict:** **DO NOT REMOVE `src/open.rs:703` OR FREEZE AN i9 RECIPE.** Every byte is **not** written before it is read (`FlatSlice::put` / `short_array` over-read up to 15 unwritten bytes into `[u8; 16]`, making `MaybeUninit`/`set_len` UB without rewriting `FlatSlice`). Meanwhile, **stale-byte safe reuse IS sound** (233/233 exact under `0xA5` poison + 10/10 malformed-input parity), and production worker pools **already avoid the fill**: on `10t_par_fused` (`wikidata-x4`), `out.resize(n + INLINE, 0)` zeroes only `31.26 MB` (`0.037 B/B`, **`0.302% Ir`**, and **`0.0016 B/B`** steady-state marginal across reps 2..4) → **`-0.124%` wall (`-0.122 ms`)** vs `#3812` (`98.552 ms` D / `98.646 ms` J).

The `#3838` lead's `9.44 ms ×1` (`37.75 ms ×4`) estimate came from `i9-prices.json`'s `pass1_out_zero_byte = 0.045 ns/B`, which was derived from a **1T OLS intercept** where runt blocks shrink `Scratch::ll` (`decode-1t` really does refill `170.96 MB` = `0.815 B/B`, `6.379% Ir`, **~`2.75%` of 1T decode**). On `10t_par_fused`, `POOLED_FROM = 64 KiB` keeps hot `~900 KiB` buffer lengths intact.

---

## 1. Read-Before-Write Proof & Empirical Counterexamples

### Is every byte of `out[..n + INLINE]` written before it is read?
**No** — on three distinct paths:

1. **`FlatSlice::put` and `FlatSlice::short_array` over-read unwritten bytes (UB under `MaybeUninit`/`set_len`):**
   - `FlatSlice::create` (`src/open/endpoint/out_scratch_flat.rs:51-65`) initializes only `v[0..256]` (atoms `0..=255`) and sets `stop = 256`.
   - `FlatSlice::put` (`lines 106-110`) and `eliminate_narrow` (`lines 1685-1693`) load fixed 16-byte arrays (`self.v[a..a + 16]`, `self.v[b..b + 16]`) whenever `m <= 16 && n <= 16`.
   - `FlatSlice::short_array(p)` (`lines 124-126`, called at `675` and `1151`) loads `self.v[p..p + 16]` for every word with `1 <= wlen < 16`.
   - For any atom `a ∈ 241..=255` or any short word ending near `stop`, the 16-byte load reads **up to 15 unwritten bytes** in `v[256..271]` and `v[stop..stop + 15]` (copying them into `inline16[code][wlen..16]`).
   - **Empirical proof (`bench_zero::prove_flatslice_overread`):** Filling `buf` with `0xCC` and calling `FlatSlice::put(flat_atom(255), flat_atom(254))` followed by `short_array` produced `proved=true`, **`atom_overread=13`**, **`short_arr_poison=13`**, **`tail_overread=8`**. Even zeroing `v[256..272]` once is insufficient because `stop` advances monotonically and `short_array(p)` over-reads `v[stop..stop + 15]` on every short word near the tape frontier.
2. **`construct_capped` early return on cap refusal (`src/open.rs:723-725`):**
   - If `over || f.m > cap.m || ns > cap.strips`, `construct_capped` returns `None` while leaving `out.len() == n + INLINE`. Any `set_len`-based scheme would expose unwritten bytes to the safe caller unless it truncated on `None`.
3. **`OutQ16` partial write (`src/open/outq.rs`):**
   - On the 233 Open Wikidata blocks (`n = 209,697,662`), `OutQ16` writes only **`82,554,880 B` (`39.37%` of `n`)**; the remaining **`127,146,510 B` (`60.63%`)** are untouched by Pass 1 until `FlatSlice` or the walk writes over them.

### Is stale-byte safe reuse sound?
**Yes.** Every over-read byte is ignored semantically: `inline16[code][wlen] = ab` and `lens[code] = wlen + 1` bound every subsequent read, and the final walk overwrites `out[..n]` (`repeat(n, out)` fills short periods).
- **233/233 Open Wikidata poison test (`bench_zero::verify_full_block_poison`):** Pre-filling `out` with `0xA5 ^ (blk.id as u8)` before every block gave **233/233 exact** parity across `OutQ16`, `strips`, `inline16[..wlen]`, `lens`, `spelling`, and `bands`.
- **Malformed-input parity (`results/malformed-parity.txt`):** All 10 malformed cases (`empty`, `header_only`, `trunc_10`, `trunc_1000`, `trunc_half`, `trunc_minus1`, `flip_header_level`, `flip_block_crc`, `flip_stream_crc`, `flip_payload`) produce the exact same `Error { kind, block, bit }` across `decode-1t`, `stream`, `par-fused`, and `decode-parallel`.

---

## 2. Live Callgrind Memset Census (`results/callgrind-census.{json,txt}`)

Measured on current `origin/master` (`bb7417c9d`, `--features par-fused,worker-kernel-stack,retained-ranks`). Under Valgrind Callgrind, `rep stosb` executes at 1 `Ir/B`, so `memset` `Ir` directly equals bytes zeroed.

| Route | Corpus | Total Ir | `Ir/B` | All `memset` Ir (%) | `construct_capped` `out.resize` Ir (%) | Calls | Notes |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| **`par-fused` 10T** | **Wikidata ×4** | **10,360,092,526** | **12.35** | **38,235,579 (0.369%)** | **31,258,404 (0.302%)** | 902 | **0.037 B/B total; 0.0016 B/B steady-state** |
| `par-fused` 10T | Wikidata ×1 | 2,616,050,854 | 12.48 | 32,776,245 (1.253%) | 30,264,779 (1.157%) | 252 | ~34 cold pool buffers (`window=40`) |
| `par-fused` 4T | Wikidata ×1 | 2,598,913,580 | 12.39 | 17,463,363 (0.672%) | 15,499,181 (0.596%) | 229 | ~17 cold pool buffers (`window=16`) |
| `stream` 4T | Wikidata ×1 | 2,522,998,701 | 12.03 | 12,286,230 (0.487%) | 10,604,054 (0.420%) | 221 | ~12 cold pool buffers |
| `inmem` 4T | Wikidata ×1 | 2,525,024,218 | 12.04 | 13,221,852 (0.524%) | 11,506,895 (0.456%) | 226 | ~13 cold pool buffers |
| **`decode-1t` 1T** | Wikidata ×1 | 2,679,799,643 | 12.78 | 172,357,199 (6.432%) | **170,957,570 (6.379%)** | 238 | **0.815 B/B** — runts shrink `Scratch::ll` |
| `reader-1t` 1T | Wikidata ×1 | 4,147,347,606 | 19.78 | 28,896,037 (0.697%) | 0 (`Cells::write_owned`: 26,772,177 / 0.646%) | 385 | `src/cells_owned.rs:70` (`n + 32`) |

**Key resolution of `#3838` vs `#3678` vs `worker-kernel-stack`:**
- `par-fused` 10T ×1 → ×4 adds only **`+993,625` bytes** across 699 extra Open blocks (**`0.0016 B/B` marginal**, `1.32 MB` extrapolated per `838.8 MB` warm decode). Almost all of the `31.26 MB` on ×4 is the one-time cold fill of the pool's `~34` `Vec::with_capacity` buffers.
- Every other `memset` caller in `par-fused` 10T ×4 is **`≤ 0.038% Ir`** (`induced_out_scratch_flat_with::<Narrow>` = `3.98M Ir / 0.038%`; `PageSettlement<true>::settle` = `0.72M / 0.007%`; `grow_edges` = `0.59M / 0.006%`; `construct_first_slot8` = `0.53M / 0.005%`; `ScanScratch::default` = `0.49M / 0.005%`).
- On **`decode-1t`**, the share jumped from `3.72%` (`#3678`, `4,595M Ir`) to **`6.38%` (`2,680M Ir`)** purely because `worker-kernel-stack` + `retained-ranks` shrank the denominator while the `170.96 MB` runt-refill stayed fixed. That belongs to `runt-ll-memset`'s safe `Scratch::small` buffer fix (no `unsafe`), not `src/open.rs:703`.

---

## 3. Real-Data Kernel Benchmark (`bench_zero`, 233 Open Wikidata blocks) & Machine-Code Parity

Pinned CPU 0, 2 warmup + 11 rotated rounds, `233/233` exact parity verified before timing. Sequential Open-only resize growth (no runts): `39 / 233` blocks, `901,700 B` zeroed (`0.004 B/B`).

| Arm | `default` med (ms) `[min, max]` | `jcc32` med (ms) `[min, max]` | Delta vs `reused_len_preserved` |
| --- | ---: | ---: | ---: |
| `reused_len_preserved` | `56.121` `[55.474, 57.363]` | `54.463` `[54.318, 55.093]` | `0.000 ms` (production warm behavior) |
| `uninit_upper_bound` *(research only)* | `56.135` `[55.623, 56.497]` | `54.895` `[54.330, 56.567]` | **`+0.014 ms` D / `+0.432 ms` J** |
| `clear_then_resize` | `62.511` `[61.882, 64.905]` | `61.255` `[60.534, 62.154]` | **`+6.390 ms` D / `+6.792 ms` J** (`0.0305` / `0.0324 ns/B` VM) |
| `reused_poison_a5` | `62.555` `[62.222, 63.464]` | `60.877` `[60.509, 62.341]` | `+6.434 ms` D / `+6.414 ms` J |

**Machine-code parity (`results/asm-parity.txt`, `objdump -d`):**
- `default` `pass1_slot8_avx2_inner`: `139 insns`, `4 vmovdqu/a`, `1 vpaddw`, `3 vzeroupper`, `0 memset calls`.
- `jcc32` `pass1_slot8_avx2_inner`: `139 insns`, `4 vmovdqu/a`, `1 vpaddw`, `3 vzeroupper`, `0 memset calls`.
- All four arms call the exact same compiled `pass1_slot8_avx2` body; the only difference is the `out` preparation call before Pass 1 (`bench_arms` has 3 `memset` call sites).

---

## 4. Promotion Pricing (`price.py`, `alpha = 0.1641`, `results/promotion-pricing.json`)

Parents (Open Wikidata ×4, 10T): `#3812` retained-ranks `98.552 ms` D / `98.646 ms` J; `atlas-stack` standalone `97.570 ms` D / `98.660 ms` J; `atlas-stack + retained` est. `94.917 ms` D / `95.772 ms` J.

| Scenario (10T ×4) | Bytes zeroed (B/B) | `delta_cpu` (×4 ms) | vs `#3812` D / J | vs `atlas` D / J | vs `a+ret` D / J | ≥ 3%? |
| --- | ---: | ---: | --- | --- | --- | :---: |
| **Actual `par-fused` 10T ×4** (`0.045 ns/B`) | 31.26M (`0.0373`) | `-1.407` | `98.430` (`-0.124%`) / `98.524` (`-0.124%`) | `97.448` (`-0.125%`) / `98.538` (`-0.124%`) | `94.795` (`-0.129%`) / `95.650` (`-0.128%`) | **NO** |
| **Warm steady-state 4×** (`0.045 ns/B`) | 1.32M (`0.0016`) | `-0.060` | `98.547` (`-0.005%`) / `98.641` (`-0.005%`) | `97.565` (`-0.005%`) / `98.655` (`-0.005%`) | `94.912` (`-0.005%`) / `95.767` (`-0.005%`) | **NO** |
| Sensitivity `0.100 ns/B` (2.2×) | 31.26M (`0.0373`) | `-3.126` | `98.280` (`-0.276%`) / `98.374` (`-0.275%`) | `97.298` (`-0.279%`) / `98.388` (`-0.275%`) | `94.645` (`-0.286%`) / `95.500` (`-0.284%`) | **NO** |
| *Counterfactual: 1T OLS bug (`1.000 B/B`)* | *838.79M (`1.0000`)* | *`-37.746`* | *`95.271` (`-3.330%`) / `95.365` (`-3.326%`)* | *`94.289` (`-3.363%`) / `95.379` (`-3.326%`)* | *`91.636` (`-3.457%`) / `92.491` (`-3.426%`)* | *(bug)* |

`1t` context (`mibz2::decode`): `170.96 MB × 0.045 ns/B = 7.69 ms` (`2.75%` of `279.71 ms` 1T i9 stage sum). Not on the 10T worker path.

---

## 5. Complete Hot-Path Zero-Fill Audit Across `src/`

| Site (`file:line`) | Buffer / operation | Route(s) | Callgrind Ir (`par-fused` 10T ×4) | Overwritten before read? | Verdict |
| --- | --- | --- | ---: | --- | --- |
| `src/open.rs:703` | `out.resize(n + INLINE, 0)` | All Open routes | `31.26M` (`0.302%`; `0.0016 B/B` steady) | **No** (`FlatSlice` 16B over-read, `None` return, `OutQ16` 39.4%) | **Keep** on worker routes (amortized); safe `Scratch::small` only for 1T `decode` (`6.38% Ir`) |
| `src/open/endpoint/out_scratch_flat.rs:890` | `endpoint.arena.resize(nodes_words, 0)` | Open OSF | `3.98M` (`0.038%`) | Partial (unused link/word slots after `nodes`) | **Keep** (grows only; amortized by reuse) |
| `src/open/endpoint/out_scratch_flat.rs:301,304,645,648,1001` | `long_table[..1024].fill(0)` (4 KiB) | Open OSF | Inside `induced_out_scratch_flat` (`<0.04%`) | No (hash table needs zero sentinels) | **Keep** (semantically required; 4 KiB L1) |
| `src/open/endpoint/out_scratch_flat.rs:137,141` | `inline16.resize(256, [0; 16])`, `lens.resize(256, 1)` | Open OSF | Inside `induced` (`<0.01%`) | No (`inline16[b][0]=b`, tail bytes unused) | **Keep** (tiny 4 KiB literal init) |
| `src/open/endpoint/out_scratch_flat.rs:1039` | `edges.resize(m, 0)` | Open OSF fused | `<0.01%` | Yes (written by wiring) | **Keep** (only grows; memory diet keeps len) |
| `src/open.rs:361,948,1291,1419,1573,1612` | `edges.resize(..., 0)` / `grow_edges` | Open | `0.59M` (`0.006%`) | Yes after wiring | **Keep** (only grows across blocks) |
| `src/open.rs:1295,1616` | `extra.resize(m, 0)` | Wide-dict Open | `0` on Wikidata | Yes (wiring) | **Keep** (rare wide path) |
| `src/open.rs:1812`, `src/open/flatq.rs:330` | `edges[..m].fill(0)` | XOR wiring (`m >= 65536`) | `0` on Wikidata | No (XOR accumulates) | **Keep** (semantically required) |
| `src/open.rs:1548` | `out.resize(n + INLINE, 0)` | `split-flatq` (opt-in) | Not enabled in `#3812` | No (same `FlatSlice` contract) | **Keep** (same pool reuse as `:703`) |
| `src/open.rs:2484` | `buf.resize(bound + INLINE, 0)` | `mtf-fold` (opt-in) | Not enabled | No | **Keep** (research feature) |
| `src/open.rs:3079,3129` | `emit` / `emit_bidirectional` `out.resize(n + INLINE, 0)` | Open fallback walk | `0` (already `>= n + INLINE`) | No (16B over-writes near `n`) | **Keep** (no-op when `out.len() >= n + INLINE`) |
| `src/open/out_tail_tour.rs:239,852,1340,1751` | `out.resize(end/n/ceiling + INLINE, 0)` | `out_tail_tour` | `0.72M` (`0.007%`, RLE1 shift growth) | No (only grows on positive RLE1 shift) | **Keep** (rare, `<0.01% Ir`) |
| `src/open/out_tail_tour/program.rs:112` | `scratch.resize(bytes, 0)` | `placed` deferred `Program` | `0` in `par-fused` | Yes (page tape writes full pages) | **Keep** (only grows) |
| `src/open/lanes.rs:461,497` | `visited.resize(f, false)`, `out.resize(cycle_bytes, 0)` | Open 4-lane walk | `0` in `par-fused` (`out_tail_tour` runs) | `visited`: no; `out`: yes (backward shift) | **Keep** (not on hot `par-fused` path) |
| `src/open/outq.rs:305,459` | `spill.ovf.resize(need, 0)` | Open `OutQ16` overflow | `0` on Wikidata | Yes | **Keep** (0 overflow chunks on Wikidata) |
| `src/open/endpoint/out_scratch_flat/retained.rs:43` | `a[..4].fill(0)` (16 B sentinel) | `retained-ranks` | Negligible (16 B/block) | No (sentinel node 0) | **Keep** (semantically required) |
| `src/cells_owned.rs:70` | `out.resize(n + 32, 0)` | `reader-1t` (`Cells`) | `0` in `par-fused` (`26.77M / 0.646%` in `reader-1t`) | No (16B/32B slack writes) | **Keep** (only runs on 1T `Cells` route) |
| `src/cells.rs:703,706,1058` | `self.buf = vec![0; ...]`, `out.resize(..., 0)` | `Cells` | `0` in `par-fused` | No (sentinel/slack) | **Keep** (cold / 1T `Cells` only) |
| `src/bwt.rs:1052,1165` | `walk_back` `out.resize(n, 0)`, `bitmap.resize(..., 0)` | `Runs` / fallback | `0` in `par-fused` (`<0.01%`) | `out`: yes | **Keep** (cold fallback) |
| `src/rle.rs:383` | `buf.resize(n + shift, 0)` | `unrle_in_place` | `0` in `par-fused` (`0.18M / 0.004%` in `reader-1t`) | Yes (immediate `copy_within`) | **Keep** (rare/1T) |
| `src/huff.rs:263,618` | `self.lut[filled_to..].fill(0)` | Huffman table build | `0.05M` (`0.002%` in 1×) | No (marks long-code slots) | **Keep** (semantically required) |
| `src/placed/contiguous.rs:546` & `budget.rs:57` | `grow(dst, end)` / `demand_zero::try_zeroed` | `decode_parallel` direct | Not used by `par-fused` | No (destination buffer) | **Separate** (already audited in `#3486`/`#3621`) |
| `src/parallel.rs:1880` | `out.clear()` (solo/finish) | `StreamDecoder` pipelined | `0` in `par-fused` | N/A (does not zero) | **Clean** |
| `src/pooled/par_fused.rs:347-350` | `POOLED_FROM = 64 KiB` pool | `par-fused` | N/A (prevents refills) | N/A | **Load-bearing** (keeps refills at `0.0016 B/B` steady) |

---

## 6. Artifacts

- `probe/` — production-API Callgrind census driver (`par-fused`, `stream`, `inmem`, `decode-1t`, `reader-1t`, `decode-parallel`).
- `bench_zero/` — 233-block Open Wikidata harness with `FlatSlice` overread proof, `0xA5` poison verification, and 4-arm rotated benchmark (`default` & `jcc32`).
- `price.py` — `plan.py` pricing comparing actual Callgrind byte counts vs the 1T OLS counterfactual.
- `results/`: `callgrind-census.{json,txt}`, `vm-bench-{default,jcc32}.json`, `asm-parity.txt`, `malformed-parity.txt`, `promotion-pricing.json`.
