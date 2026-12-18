# Deferred-Tour Writer Cost (`decoder-composition--deferred-tour-writer-cost`)

**Verdict: DECISIVE-STOP** (scoped to the five writer mechanisms tested here; zero edits to `src/`, `Cargo.*`, queue, or 0.5.33 release; zero i9 spend).

**Base pin:** `origin/master` @ `c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b` (#3612 Qbase production port).  
**Frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md) (committed at `376aed5339fdc10ca605f25d3148913def703178` before any timing run).  
**Corpus:** Wikidata ×4 (`4 × corpora/wikidata.bz2`, x1 SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, decoded `838,800,784 B`, **932/932** deferred-tour programs accepted).  
**Host:** 4-vCPU Intel Xeon @ 2.30 GHz (AVX2/BMI2/PCLMULQDQ, `rustc 1.99.1`, Linux). Every heavy build and matched sweep held `/tmp/mibz2-antigravity-1001-heavy.lock`.

---

## Executive Summary

We tested whether we can make Qbase's deferred-tour writer (`src/open/out_tail_tour/program.rs`) do substantially less work on Wikidata ×4 through the full-buffer Rust `decode_parallel` direct route (`attempt_budget`, fallback charged) by (1) replacing `Program::spell`'s 16-code `low[]`/bitmask loop and GLIBC `memcpy` calls on `LONG` words (Arms `A`, `B`, and post-screen refinement `R`), and/or (2) spelling into an L1-hot 8 KiB staging tile and flushing to `dst` in one single-pass fused PCLMULQDQ CRC + regular (`_mm_store_si128`, Arm `C`) or non-temporal (`_mm_stream_si128`, Arm `D`) store loop so `dst` is never read back for CRC.

**Result:** **None of the candidate arms beat unchanged Qbase (`Q`) on the complete decoder once x86 JCC-32B branch alignment is controlled.**

1. **A major JCC-32B alignment trap in `default` `Qbase` (`Program::spell`):**
   - In the `default` build, Arms `B` and `C` appeared to win **`-2.3%` to `-6.5%`** on `W = 4` full-call API wall (`default-ref-w4`: `B` `0.9353 [0.8974, 0.9748]`, `9/9`; `C` `0.9368 [0.8980, 0.9772]`, `8/9`).
   - Under the frozen `JCC-32B` control (`-x86-align-branch-boundary=32 -x86-align-branch=fused+jcc+jmp`), unchanged **`Q` itself sped up by `-8.5%` wall / `-8.7%` user CPU** (`762.77 → 698.18 ms`, `2.3973 → 2.1878 s` user CPU at `W = 4`; `2.3607 → 2.1349 s` at `W = 1`).
   - `objdump -d` on `default` `Q::spell` confirms two macro-fused hot-loop branches crossing 32-byte boundaries (`0xacffd: cmp $0xff,%rbp; je` across `0xad000`, and `0xad01d: cmp %rax,%r13; jbe` across `0xad020`), which `JCC-32B` pads cleanly.
   - Once aligned (`jcc-w4`, `n = 9`), unchanged **`Q` beat every candidate arm**: `A` `1.0600` CPU, `B` `1.0152` CPU (`1.0397` API), `C` `1.0191` CPU (`1.0267` API), `D` `1.0447` CPU (`1.0508` API).

2. **Why each mechanism failed to beat aligned `Q`:**
   - **What work disappeared vs what it cost in instruction translation (`A`, `B`, `R`):**
     - Census of all **932** Wikidata ×4 deferred-tour programs (`106,270,324` codes): **81.56%** (`86,672,284`) are 1-byte literals (`w < 256`, only `10.33%` of bytes), **12.00%** (`12,749,880`) are short multi-byte words (`8.38%` of bytes), **0.015%** (`15,956`) are zero-length edited codes, and **6.43%** (`6,832,204`) are `LONG` words carrying **81.29%** (`681,822,048 B`, mean `99.8 B`) of all decoded output.
     - `objdump` shows LLVM **already auto-vectorizes** `Q::spell`'s 16-code unpack (`psubusw` + `pcmpeqw` + `packsswb` + `pmovmskb` + `pand` + `packuswb`), so `Q` already skips dictionary lookups for all `86.67M` literals and emits consecutive literal runs in bulk 16-byte stores (including `1.93M` all-literal groups = `29.3%`).
     - Arm `A` (safe 2× lookup) and Arm `B` (`spell_codes_until_long` + `copy_long_slice`) eliminated `6.83M` GLIBC `memcpy` PLT calls and `10.30M` redundant `i == prev` `low[]` copies, **but paid back more** by performing `106.27M` dictionary lookups (`5.4×` more) and `86.67M` 1-byte-stride overlapping 16B stores instead of bulk literal runs (`A`: `+139.4 ms` / `+28.7%` slower finish; `B`: `1.0310` user CPU vs `jcc-Q`).
     - Post-screen refinement Arm `R` (explicit SSE2 pack+mask with `if mask == 0` and `if i > prev` to skip the `10.30M` redundant `low[]` copies, plus B5 hoisted lookup and inline `LONG` copy) regressed even against `default` `Q` (`1.0253` API, `1.0276` CPU, `520.06` vs `485.46 ms` prefaulted finish) because adding the `~50%`-entropy `if i > prev` branch across `19.60M` non-literals turned `Q`'s branchless store into ~10M branch mispredictions.
   - **What work disappeared vs what it cost in avoiding CRC read-back (`C`, `D`):**
     - Arm `C` (8 KiB L1 tile + single-pass fused PCLMULQDQ CRC + aligned `_mm_store_si128`) eliminated **100%** of `dst` read-back for CRC (`69.0 ms` / `0.082 ns/B` in `diag-Q`), **but** buffering `838.8 MB` through an 8 KiB tile and flushing it to `dst` added **`~99.5 ms` (`0.119 ns/B`)** of extra copy traffic (`diag-C` prefaulted finish `442.86 ms` vs `diag-B` `411.11 ms`, `+31.75 ms` net overhead over `B`, and `1.0191` CPU vs `jcc-Q`).
     - Arm `D` (identical to `C` with non-temporal `_mm_stream_si128` + `_mm_sfence()`) regressed further in both compute (`475.96 ms` prefaulted finish, `+33.1 ms` slower than `C`) and kernel time (`med_sys_s` `+48 ms` in `jcc-w4`, `+58 ms` in `default-w1`), scoring `1.0508 [1.0040, 1.0997]` API and `1.0447 [1.0260, 1.0638]` CPU (`1/9` wins) in `jcc-w4`. On fresh demand-zero 4 KiB pages, kernel zeroing (`clear_page_erms`) already populates the page in L1/L2 cache; issuing `_mm_stream_si128` to cache-resident dirty lines pays eviction penalties rather than avoiding RFO.

3. **Did the complete decoder get faster?** **No.** Under the frozen dual-build rule (`default` AND `JCC-32B` on fresh Wikidata ×4 at `W = 4`), no candidate arm improved complete-call `api_ms` or `cpu_s`. Minor page faults (`±0.1%`) and peak RSS (`VmHWM`, `880.5–881.9 MiB`, `±0.15%`) were invariant across all arms.

4. **Smallest justified next experiment:**
   - **Targeted `LONG`-only inline copy on unchanged `Q::spell` under `JCC-32B`:** Keep `Q::spell`'s exact branchless auto-vectorized 16-code `low[]`/mask loop untouched (zero new branches, zero added literal lookups), and replace **only** the single `LONG` `dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes)` line (`6.83M` GLIBC `memcpy` PLT calls for `681.8 MB`, mean `99.8 B`, verified in `objdump` at `0xad091`/`0xb11fe`) with an inline 32B/16B slice copy (`#![forbid(unsafe_code)]` safe Rust or `copy_long_slice`), measured strictly under `JCC-32B` (and checking whether `Q`'s own 8.7% JCC-32B alignment sensitivity reproduces on the i9-10900K).
   - **Do not** pursue tile-buffered CRC fusion or NT stores on fresh 4 KiB pages; removing CRC read-back (`0.05–0.08 ns/B`) cannot amortize an extra full-output copy (`~0.12 ns/B`), and NT stores regress on freshly zero-faulted cache-resident 4 KiB pages.

---

## 1. Exactness and Safety Verification

Every arm passed all gates before timing:
- **Unit tests (`cargo test --release --lib`):**
  - `Q`: **297/297 passed** (`0 failed`, including added `dtwc_emit_alignments_and_tile_boundaries` testing all 8 alignments `0..=31`, counts `0..=1200`, zero-length edited codes, huge 70 KiB `LONG` words, and `scalar` vs `detect` CRC parity).
  - `A`, `B`, `C`, `D`: **296/296 passed** (skipping only the unrelated 225 s `bwt::tests::room_walk_crafted_permutations`), plus all 14 `open::out_tail_tour::program::*` and `placed::contiguous::budget::*` tests on `D` and `R`.
- **Full-corpus exactness & malformed-input parity (`dtwc verify`):**
  - All 6 arms (`Q`, `A`, `B`, `C`, `D`, `R` in `default`; `Q`, `A`, `B`, `C`, `D` in `JCC-32B`) decoded all 4 copies of `wikidata.bz2` (`838,800,784 B`) byte-identically to `mibz2::decode` at `W = 4` and `W = 1`, with **932/932** deferred-tour programs accepted (zero fallbacks) and 100% error parity across 4 truncations, 3 mid-stream bit-flips, and 1 combined-CRC flip.
- **B5 safety audit:** Every staged `unsafe` block (`spell_codes_until_long`, `copy_long_slice`, `clmul_copy_64n`, `_mm_sfence`, and `R`'s SSE2 unpack) documents its exact pointer, length, alignment, disjointness, and dictionary-index invariants in `stage.py`.

---

## 2. Exact 932-Program Deferred-Tour Census (Wikidata ×4)

From `raw/census-q.jsonl` (`DTWC_CENSUS=1`, `W = 1`, `838,800,784 B`, `932` programs):

| Metric | Count | Share |
| --- | ---: | ---: |
| Total `u16` tape codes | 106,270,324 | 100.00% of codes |
| 1-byte literals (`w < 256`) | 86,672,284 | **81.56%** of codes / 10.33% of bytes (`86,672,284 B`) |
| Short multi-byte (`w >= 256`, `len 1..=16`) | 12,749,880 | 12.00% of codes / 8.38% of bytes (`70,270,884 B`) |
| Zero-length edited codes (`len == 0`) | 15,956 | 0.015% of codes / 0.00% of bytes |
| `LONG` words (`len >= 17`) | 6,832,204 | **6.43%** of codes / **81.29%** of bytes (`681,822,048 B`, mean `99.8 B`) |
| — `LONG` `17..=32 B` | 1,865,240 | 27.30% of `LONG` |
| — `LONG` `33..=64 B` | 2,321,424 | 33.98% of `LONG` |
| — `LONG` `>= 65 B` | 2,645,540 | **38.72%** of `LONG` |
| 16-code groups (`groups_16`) | 6,600,088 | — |
| All-literal groups (`mask == 0`) | 1,934,344 | **29.31%** of groups (`30.95M` literals) |
| Redundant `i == prev` `low[]` copies in `Q` | 10,298,352 | `164.8 MB` of immediately overwritten 16B stores |

---

## 3. Primary Paired Results (`W = 4`, Fresh Destination, `n = 9` Interleaved Rounds)

### 3a. `default` build (`raw/default-w4.jsonl`)

| Arm | Med API ms | API ratio [95% CI] | Wins | Med CPU s | CPU ratio [95% CI] | Med user s | Med sys s | Med flt | HWM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `Q` | 762.77 | 1.0000 (control) | — | 2.9395 | 1.0000 (control) | 2.3973 | 0.5885 | 210,920 | 881.7 |
| `A` | 812.53 | 1.0713 [1.0336, 1.1105] | 1/9 | 3.2159 | 1.0743 [1.0451, 1.1044] | 2.5988 | 0.5791 | 210,729 | 881.1 |
| `B` | 741.77 | 0.9766 [0.9436, 1.0108] | 6/9 | 2.8827 | 0.9758 [0.9501, 1.0023] | 2.3038 | 0.5593 | 210,894 | 881.6 |
| `C` | 739.83 | 0.9742 [0.9413, 1.0083] | 6/9 | 2.8671 | 0.9706 [0.9443, 0.9977] | 2.2806 | 0.5712 | 210,738 | 880.8 |
| `D` | 743.07 | 0.9970 [0.9698, 1.0250] | 4/9 | 2.9270 | 1.0012 [0.9749, 1.0282] | 2.3350 | 0.6055 | 210,605 | 880.5 |

### 3b. `JCC-32B` build (`raw/jcc-w4.jsonl`) — exposes the `default` `Q` alignment trap

| Arm | Med API ms | API ratio [95% CI] | Wins | Med CPU s | CPU ratio [95% CI] | Med user s | Med sys s | Med flt | HWM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `Q` | **698.18** | 1.0000 (control) | — | **2.7153** | 1.0000 (control) | **2.1878** | 0.5351 | 210,932 | 881.9 |
| `A` | 756.22 | 1.0278 [0.9671, 1.0922] | 2/9 | 2.9055 | 1.0600 [1.0321, 1.0887] | 2.3801 | 0.5282 | 210,917 | 881.6 |
| `B` | 749.61 | 1.0397 [0.9594, 1.1267] | 4/9 | 2.7540 | 1.0152 [0.9874, 1.0438] | 2.3010 | 0.4838 | 210,937 | 881.9 |
| `C` | 718.27 | 1.0267 [0.9718, 1.0847] | 3/9 | 2.7836 | 1.0191 [0.9997, 1.0388] | 2.2413 | 0.5183 | 210,913 | 881.7 |
| `D` | 725.47 | 1.0508 [1.0040, 1.0997] | 1/9 | 2.8329 | 1.0447 [1.0260, 1.0638] | 2.2647 | 0.5827 | 210,888 | 881.6 |

### 3c. Post-screen refinement Arm `R` (`default`, `W = 4`, `n = 9`, `raw/default-ref-w4.jsonl`)

| Arm | Med API ms | API ratio [95% CI] | Wins | Med CPU s | CPU ratio [95% CI] | Med user s | Med sys s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `Q` | 774.23 | 1.0000 (control) | — | 2.9734 | 1.0000 (control) | 2.3964 | 0.5725 |
| `B` | 746.53 | 0.9353 [0.8974, 0.9748] | 9/9 | 2.8831 | 0.9549 [0.9428, 0.9672] | 2.3041 | 0.5692 |
| `C` | 725.52 | 0.9368 [0.8980, 0.9772] | 8/9 | 2.8257 | 0.9510 [0.9144, 0.9891] | 2.2313 | 0.5671 |
| `R` | 797.56 | 1.0253 [0.9691, 1.0848] | 4/9 | 2.9992 | 1.0276 [0.9831, 1.0742] | 2.4431 | 0.6130 |

---

## 4. Work-per-Byte (`W = 1`) and Isolated `finish` Decomposition

### 4a. `W = 1` full-call user CPU (fresh destination)

- `default-w1.jsonl` (`n = 9`): `Q` `2.3607 s` user (`2.8441 s` CPU), `A` `2.5537 s` (`1.0875×`), `B` `2.3181 s` (`0.9789×`), `C` `2.2910 s` (`0.9694×`), `D` `2.3109 s` (`0.9813×`, `sys_s` `0.5458` vs `0.4881 s`).
- `jcc-w1.jsonl` (`n = 6` complete rounds before per-command timeout): `Q` **`2.1349 s`** user, `A` `2.3031 s` (`1.0905×`), `B` `2.1144 s` (`0.9924 [0.9589, 1.0271]`), `C` `2.1421 s` (`1.0205 [0.9594, 1.0855]`), `D` `2.2603 s` (`1.0740 [1.0270, 1.1231]`).

### 4b. Isolated `Program::emit` (`finish`) diagnostic (`W = 1`, `DTWC_PREFAULT=1`, `default` build, median of 3, `raw/diag-finish.jsonl`)

Diagnostic decomposition only (prefaulting is never counted as a speedup):

| Arm | `finish_ms` | `finish` ns/B | `crc_ms` | `crc` ns/B | `spell` (+flush) ms | `spell` (+flush) ns/B | Δ vs `Q` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `Q` | 485.46 | 0.5788 | 69.00 | 0.0823 | 416.45 | 0.4965 | — |
| `A` | 624.85 | 0.7449 | 67.51 | 0.0805 | 557.34 | 0.6644 | +139.39 ms (+28.7%) |
| `B` | 411.11 | 0.4901 | 67.72 | 0.0807 | 343.39 | 0.4094 | −74.35 ms (−15.3%, on `default` `Q`) |
| `C` | 442.86 | 0.5280 | fused | 0.0000 | 442.86 | 0.5280 | −42.60 ms (+31.75 ms vs `B`) |
| `D` | 475.96 | 0.5674 | fused | 0.0000 | 475.96 | 0.5674 | −9.50 ms (+64.85 ms vs `B`) |
| `R` | 520.06 | 0.6200 | 69.42 | 0.0828 | 450.64 | 0.5372 | +34.60 ms (+7.1%) |

---

## 5. Reproduction

```sh
# 1. Build verified Wikidata corpus (SHA-256 82f65ace...9915)
# 2. Stage arms from pinned master c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b
for arm in Q A B C D R; do
  python3 research/composition-probes/deferred-tour-writer-cost/stage.py \
    c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b "$arm" "/tmp/dtwc/$arm"
done
# 3. Build under both default and JCC-32B, verify exactness + tests, and run interleaved rounds
#    holding /tmp/mibz2-antigravity-1001-heavy.lock
python3 research/composition-probes/deferred-tour-writer-cost/analyse.py \
  research/composition-probes/deferred-tour-writer-cost/raw/default-w4.jsonl \
  research/composition-probes/deferred-tour-writer-cost/raw/jcc-w4.jsonl
```
