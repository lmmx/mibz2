# Consumer-Side Slot Preparation Dissection & Invariant-Hoisted Fast Path (`cells-slot-consumer-fastpath`)

**Investigation:** `grothendieckian-synthesis--cells-slot-consumer-fastpath`
**Mechanism:** `cells-slot-consumer-trusted-injective-hoist`
**Base commit:** `01f755059330939e6123cd03e259dd2d09336798`
**Corpus:** `wikidata.bz2` (`sha256: 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 12 pinned windows from `bench/wikidata.json`, 431 blocks, 209,700,196 decoded bytes; 198 blocks admitted by `Kernel::slots` density/sparse gates, 228 blocks admitted by `Kernel::slots_lazy` gates)
**Scope & honesty notice:** Container-first measurement only (`Linux x86-64`, 2-vCPU `Intel Xeon @ 2.30GHz` AVX2/BMI2, `rustc 1.100.0`, pinned CPU 0 `CLOCK_THREAD_CPUTIME_ID`, both default portable `base` and `JCC-32B`-aligned builds, plus deterministic `valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes`). **Zero edits to `src/`, zero i9 run queued.** On the 8–10-worker i9 default route, `OpenCells` handles most Wikidata blocks and `LazyCells` runs on fallback blocks (`Cells` runs below 8 workers); T97 must establish actual i9 worker route share before any production integration or i9 queue entry is justified.

---

## 1. Bounded Question & Companion Scope

This investigation is the **zero-producer-change, consumer-side companion** to `grothendieckian-synthesis--cells-slot-preparation` (T98 producer-handoff levers: producer-side counts, direct merged-letter production, or avoiding unnecessary initialisation) and is separate from T97 (`decoder-composition--shipped-parallel-phase-table`).

1. **Exact attribution:** On real Wikidata run records produced by the unmodified `mibz2::runs::front`, split `Kernel::slots` (`src/cells.rs:583-797`) and `Kernel::slots_lazy` (`src/cells_lazy.rs:151-404`) per letter into:
   - Pass-1 per-byte letter counts, primary-row location, validation, and `c != prev` merging (`census`),
   - Pass-2 record merging & `if i == ia` loop control,
   - Pass-2 actual slot/entry stores,
   - Fixed setup (256-byte single-byte arena, prefix sum, guards, `nt[256]`), and
   - Buffer growth / zeroing (`self.buf` and `out.resize`) across cold-to-warm and steady-state recycled `out` regimes.
2. **One consumer-only mechanism (`cells-slot-consumer-trusted-injective-hoist`):** Leave `mibz2::runs::front` (its `u16` record stream, instruction count, and memory traffic) and `write_owned` **100% unchanged**. Exploit only invariants already cheap or already established:
   - `Runs.trusted` (`src/runs.rs:148`, already maintained by `front_avx2`/`front_scalar` for `fill_avx2_trusted`): eliminates per-record `len == 0 || len > 127`, `checked_add`, and `row != n` checks on trusted input (exact verbatim `C0` fallback on untrusted input).
   - `s2u_injective(&b.seq_to_unseq, b.eob)`: O(1) per-block check (`<= 256` bytes, 47 instructions, `0.02 Ir/letter`) guaranteeing that consecutive maximal runs never share a byte, so any record with `len < 127` is a complete non-merging maximal run (`98.7%–98.8%` of Wikidata letters).
   - 256-record `NO_MARK` batch hoisting in Pass 1 (`row > p || p - row >= chunk_recs * 127`), direct `(ia, ib, cz, off, total)` capture on the single marked run (eliminating the post-loop backward/forward `ia..ib` scan), and `[0..ia)` / marked-run / `[ib..nrec)` loop splitting in Pass 2 (eliminating `if i == ia` and next-record lookahead reads on `len < 127`), with an outlined `#[cold] consume_127_run` helper (`C1`: 100% portable scalar; `C2`: `C1` + AVX2 16-record `len < 127` Pass-1 fast path).
3. **Combined accounting rule (`1001-chatgpt.md`):** Price `runs::front` + `s2u_injective` + slot preparation **together** against unchanged `C0`, verifying bit-identical slots, entries, `tby`, `nt[256]`, primary mark, route decisions (`Refusal`), and decoded output.

---

## 2. Real Wikidata Census & Buffer-Zeroing Audit (431 Blocks)

| Subset | Blocks | `s2u_injective` | Rows | `u16` Recs | Letters | Recs/L | `len==127` Recs | Continuation Merges | Runs Starting `127` | Clean 16-Rec Chunks (0 `127`s) | `NO_MARK` 256-Rec Batches |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All Wikidata** | 431 | `431/431` (100%) | 209,706,557 | 16,327,418 | 15,148,121 | 1.0779 | 7.23% | 7.22% | **1.14%** | **83.42%** | **96.24%** |
| **Eager-admitted** (`slots` gate) | 198 | `198/198` (100%) | 178,198,940 | 12,276,881 | 11,258,081 | 1.0905 | 8.31% | 8.30% | **1.31%** | **81.38%** | **96.62%** |
| **Lazy-admitted** (`slots_lazy` gate) | 228 | `228/228` (100%) | 205,197,794 | 15,583,349 | 14,427,171 | 1.0801 | 7.43% | 7.42% | **1.18%** | **82.97%** | **96.53%** |

*Note:* 198 blocks pass `Kernel::slots`'s pre-induction gates (`recs.len()*10 < n && recs.len()*64 >= n`); 2 of those later hit `Refusal::Budget` inside `induce_cells` (matching T92's 196 fully-completed eager blocks).

### Buffer Growth / Zeroing Audit (`self.buf` and `out`)

Under realistic `src/parallel.rs::pop_free_out` recycling (where `out` retains the previous block's RLE1-decoded length `~n`, modeled here by `out.truncate(b.n)` after each block):

| Mode | Regime | `buf` Grows (MiB) | `out` Grows / Zeroed (MiB) | Final `buf` / `out.cap` |
|---|---|---:|---:|---:|
| **Eager** (198 blks) | Cold-to-warm, recycled `out` | 10 (56.22 MiB) | 10 (0.64 MiB) | 6.01 / 0.78 MiB |
| **Eager** (198 blks) | **Steady-state warm, recycled `out`** | **0 (0.00 MiB)** | **0 (0.00 MiB)** | 6.01 / 0.91 MiB |
| **Eager** (198 blks) | Steady-state warm, cleared `out` | 0 (0.00 MiB) | 198 (85.92 MiB) | 6.01 / 0.91 MiB |
| **Lazy** (228 blks) | Cold-to-warm, recycled `out` | 11 (114.82 MiB) | 50 (15.12 MiB) | 11.25 / 2.54 MiB |
| **Lazy** (228 blks) | **Steady-state warm, recycled `out`** | **0 (0.00 MiB)** | **44 (14.27 MiB)** | 11.25 / 1.81 MiB |
| **Lazy** (228 blks) | Steady-state warm, cleared `out` | 0 (0.00 MiB) | 228 (178.89 MiB) | 11.25 / 1.81 MiB |

- **Eager steady-state zeroing is genuinely zero:** `BPAD + 8 * letters <= 720 KiB < 900 KiB`, so recycled `out` never grows or zeroes in warm steady state.
- **Lazy steady-state zeroing is nonzero on 44/228 blocks (`14.27 MiB`/pass):** because `bend = BPAD + 5*letters + 8*letters = 128 + 13*letters`, any block with `letters > 69,221` exceeds a `~900 KiB` recycled `out.len()` and triggers `out.resize(bend, 0)` even though `out.capacity()` is already `1.81 MiB`. At ~10–15 GB/s `memset`, `14.27 MiB` is `~1.0–1.5 ms` (~1% of `slots_lazy`) — real but small compared to Pass-1/Pass-2 instruction overhead.

---

## 3. Exact Callgrind+Cachegrind Attribution of Unchanged `C0` (Stride-4)

Stride-4 real Wikidata blocks: **50/198 eager** (`2,866,462` letters, `3,122,610` records) and **57/228 lazy** (`3,552,117` letters, `3,842,185` records; same 57 blocks as T92), warm pre-sized buffers, `--cache-sim=yes --branch-sim=yes --toggle-collect="*run_loop*"`.

### 3a. Cost Split of Shipped `Kernel::slots` (`72.17 Ir/L`) & `Kernel::slots_lazy` (`57.89 Ir/L`)

| Bucket | Eager `Ir/L` (% of `slots`) | Eager `D1m` | Eager `Bcm` | Lazy `Ir/L` (% of `slots_lazy`) | Lazy `D1m` | Lazy `Bcm` |
|---|---:|---:|---:|---:|---:|---:|
| *(Producer context: `runs::front_avx2`)* | *28.79* | *448,207* | *214,475* | *28.63* | *544,636* | *256,183* |
| **1. Pass-1 `census_c0`** (counts + primary + validate + `c!=prev`) | **30.25** (41.9%) | 98,412 | 81,269 | **30.05** (51.9%) | 120,988 | 92,430 |
| **2. Pass-2 record merge + `i==ia` loop** (`mergefloor` exact) | **19.89** (27.6%) | 97,666 | 81,204 | **19.82** (34.2%) | 120,165 | 92,304 |
| **3. Pass-2 actual slot/entry stores** (+ monolithic spill delta) | **~22.00** (30.5%) | **~1,279,409** (86.7%) | ~0 | **~8.00** (13.8%) | **~293,488** (54.9%) | ~0 |
| **4. Fixed setup** (256B arena, prefix sum, guards) | **0.03** (0.04%) | 335 | 284 | **0.02** (0.03%) | 385 | 254 |
| **5. Buffer growth / zeroing** (warm steady state) | **0.00** (0.00%) | 100 | 4 | **0.00** (0.00%) | 114 | 4 |
| **Total slot prep (`C0` monolithic)** | **72.17** (100%) | **1,476,150** | **162,486** | **57.89** (100%) | **534,641** | **184,893** |

**Key diagnostic finding:**
- **Fixed setup (`0.02–0.03 Ir/L`) and steady-state buffer growth (`0.00 Ir/L` warm) are negligible.**
- **On Lazy (`slots_lazy`), `86.1%` of all instructions (`49.87` of `57.89 Ir/L`) are pure record-scanning/merging/validation overhead** — the actual 4B bottom-entry + 1B `tby` stores take only **`~8.0 Ir/L`** and **`0.083 D1m/letter` (4.1× fewer L1d misses per letter than Eager)**!
- **On Eager (`slots`), `69.5%` of instructions (`50.14` of `72.17 Ir/L`) are the same Pass-1/Pass-2 overhead**, while the remaining `~22.0 Ir/L` of 20B top-slot + 8B scattered bottom-slot writes generate **`86.7%` of all `slots` L1d cache misses (`0.446 D1m/letter`)** — explaining why Eager hits a cache-write floor sooner than Lazy when instructions are removed.

---

## 4. Combined Comparison: `runs::front` + `s2u_injective` + Slot Preparation

### 4a. Callgrind+Cachegrind (Stride-4 Real Wikidata, Combined)

| Mode & Arm | `runs::front` Ir/L | `s2u_inj` Ir/L | Pass-1 `census` Ir/L | Pass-2 + `consume_127` Ir/L | **Slot Prep Ir/L (`Δ%`)** | **Combined Ir/L (`Δ%`)** | Combined `Dr/L` | Combined `Dw/L` | Combined `D1m/L` | Combined `Bcm/L` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Eager `C0`** | 28.79 | 0.00 | 30.25 | 41.92 | **72.17** | **100.96** | 12.52 | 9.20 | 0.6724 | 0.1316 |
| **Eager `C1` (scalar)** | 28.79 | 0.02 | 14.31 | 30.47 | **44.78** (`-38.0%`) | **73.59** (`-27.1%`) | 9.32 | 9.25 | 0.6735 | 0.1358 |
| **Eager `C2` (AVX2 P1)** | 28.79 | 0.02 | 5.01 | 30.47 | **35.48** (`-50.8%`) | **64.30** (`-36.3%`) | 8.65 | 9.26 | 0.6735 | 0.1554 |
| **Lazy `C0`** | 28.63 | 0.00 | 30.05 | 27.84 | **57.89** | **86.54** | 11.50 | 7.19 | 0.3055 | 0.1243 |
| **Lazy `C1` (scalar)** | 28.63 | 0.02 | 14.31 | 19.01 | **33.32** (`-42.4%`) | **61.98** (`-28.4%`) | 8.64 | 7.24 | 0.3056 | 0.1284 |
| **Lazy `C2` (AVX2 P1)** | 28.63 | 0.02 | 4.98 | 19.01 | **23.99** (`-58.6%`) | **52.65** (`-39.2%`) | 7.97 | 7.24 | 0.3056 | 0.1465 |

- `runs::front_avx2` is **bit-for-bit identical** (`82,514,160 Ir` eager / `101,712,300 Ir` lazy) across `C0`, `C1`, and `C2`: **zero added producer work, zero extra memory traffic**.
- `s2u_injective` costs **`0.02 Ir/letter`** (`0.03%` of combined Ir).
- Splitting `[0..ia)`/`[ib..nrec)` and removing lookahead reads cuts Pass-2 `Dr` by **`-63%` eager** (`20.60M -> 7.69M` inside `slots_c1`) and **`-60%` lazy** (`18.07M -> 7.26M` inside `slots_lazy_c1`).

### 4b. Paired Container Wall Time (`taskset -c 0`, `CLOCK_THREAD_CPUTIME_ID`, Alternating AB/BA)

Full admitted sets: **198 eager blocks (`11.26M` letters)** and **228 lazy blocks (`14.43M` letters)**. Warm `n = 11` rounds; L3-cold (64 MiB scrub before every arm) `n = 7` rounds.

| Mode & Build | Scope | `C0` med (ms) | `C1` scalar med (`Δ%`, 95% CI, disj) | `C2` AVX2-P1 med (`Δ%`, 95% CI, disj) | `%` of Whole `Cells`/`LazyCells` Decode |
|---|---|---:|---|---|---:|
| **Eager `base` warm** | **Combined (`front+slots`)** | 151.20 | **131.06** (`-13.09%`, `[0.855, 0.893]`, YES) | **125.19** (`-17.39%`, `[0.804, 0.883]`, no) | `17.85% -> 14.78%` (`-3.07 pp`) |
| **Eager `base` warm** | `slots-only` | 98.84 | **77.33** (`-21.55%`, `[0.763, 0.808]`, YES) | **68.21** (`-30.28%`, `[0.675, 0.729]`, YES) | `11.67% -> 8.05%` |
| **Eager `JCC-32B` warm** | **Combined (`front+slots`)** | 146.68 | **121.67** (`-17.05%`, `[0.786, 0.919]`, no) | **117.27** (`-18.07%`, `[0.739, 0.842]`, YES) | `11.71% -> 9.36%` (`-2.35 pp`) |
| **Eager `JCC-32B` warm** | `slots-only` | 93.71 | **73.32** (`-22.51%`, `[0.737, 0.794]`, YES) | **71.48** (`-26.13%`, `[0.707, 0.774]`, YES) | `7.48% -> 5.70%` |
| **Eager `JCC-32B` L3-cold** | **Combined (`front+slots`)** | 147.57 | **127.50** (`-13.49%`, `[0.755, 0.936]`, YES) | **125.98** (`-17.52%`, `[0.732, 0.884]`, YES) | `12.40% -> 10.58%` |
| **Eager `JCC-32B` L3-cold** | `slots-only` | 94.45 | **75.26** (`-20.66%`, `[0.733, 0.984]`, no) | **67.74** (`-28.02%`, `[0.694, 0.755]`, YES) | `7.93% -> 5.69%` |
| **Lazy `base` warm** | **Combined (`front+slots`)** | 163.63 | **131.27** (`-20.17%`, `[0.779, 0.852]`, no) | **117.12** (`-29.20%`, `[0.706, 0.722]`, YES) | `13.09% -> 9.37%` (`-3.72 pp`) |
| **Lazy `base` warm** | `slots-only` | 101.34 | **68.11** (`-33.79%`, `[0.648, 0.685]`, YES) | **54.56** (`-46.54%`, `[0.526, 0.547]`, YES) | `8.11% -> 4.37%` |
| **Lazy `JCC-32B` warm** | **Combined (`front+slots`)** | 160.55 | **125.76** (`-23.15%`, `[0.756, 0.798]`, YES) | **121.61** (`-24.25%`, `[0.732, 0.787]`, YES) | `14.24% -> 10.79%` (`-3.45 pp`) |
| **Lazy `JCC-32B` warm** | `slots-only` | 96.31 | **60.28** (`-36.87%`, `[0.613, 0.652]`, YES) | **56.98** (`-38.67%`, `[0.576, 0.636]`, YES) | `8.54% -> 5.05%` |
| **Lazy `JCC-32B` L3-cold** | **Combined (`front+slots`)** | 156.59 | **124.75** (`-20.95%`, `[0.771, 0.821]`, YES) | **119.78** (`-23.21%`, `[0.749, 0.786]`, YES) | `14.36% -> 10.98%` |
| **Lazy `JCC-32B` L3-cold** | `slots-only` | 97.75 | **60.67** (`-39.25%`, `[0.593, 0.657]`, YES) | **57.22** (`-38.53%`, `[0.577, 0.634]`, YES) | `8.96% -> 5.25%` |

---

## 5. Disassembly Audit (`objdump -dC`) & Why Portable Scalar `C1` Dominates `C2`

| Function | insns | `vzeroupper` | `ymm` | `rsp` reads | `rsp` writes | Notes |
|---|---:|---:|---:|---:|---:|---|
| `s2u_injective` | 47 | 0 | 0 | 0 | 2 | O(1) 256B bitset check (`0.02 Ir/L`) |
| `consume_127_run` | 29 | 0 | 0 | 0 | 0 | Outlined `#[cold]`, 0 spills |
| `census_c0` | 265 | 0 | 0 | 5 | 5 | Shipped Pass 1 |
| `census_c1_trusted_injective` | 223 | **0** | **0** | 20 | 17 | Portable scalar; 0 SIMD/vzeroupper |
| `census_c2_avx2_inner` | 370 | 4 | 17 | 23 | 26 | Adds `+56k/+64k` Bcm on 16-rec 127-chunk branch |
| `slots_c0` -> `slots_c1` | 607 -> 491 | 0 | 0 | 52 -> 61 | 21 -> 20 | Pass-2 `Dr` cut `-63%` |
| `slots_lazy_c0` -> `slots_lazy_c1` | 875 -> 880 | 0 | 0 | 157 -> 160 | 69 -> 64 | Pass-2 `Dr` cut `-60%` |

Once branch alignment is controlled (`JCC-32B`), **100% portable scalar `C1` captures `94%–95%` of `C2`'s combined wall speedup** (`-23.15%` vs `-24.25%` combined lazy warm; `-39.25%` vs `-38.53%` L3-cold lazy slots-only; `-17.05%` vs `-18.07%` combined eager warm) with **zero AVX2, zero `vzeroupper`, zero architecture-specific unsafe, and lower `Bcm`** (`456k` vs `521k` lazy; `389k` vs `446k` eager). `C2`'s 16-record `if movemask(eq) == 0` branch mispredicts on the 17%–19% of chunks containing a `127` record while still issuing the same 16 scalar L1d `cnt[c+1] += 1` RMWs per chunk.

---

## 6. Verification & Verdict

- **Exactness (`cargo test` + `verify`):**
  - 3/3 adversarial unit test suites PASS (exact multiples of 127, 16- and 256-record chunk-boundary 127-chains, primary row swept across all chunk seams, non-injective `seq_to_unseq` fallback, malformed `len == 0` / `len == 128` / `row != n` / `n == 0` / `p >= n` rejection, sparse/dense refusals).
  - **431/431 real Wikidata blocks PASS** (both normal and `forced=true`): 0 mismatches on `Refusal`, `letters`, `Layout`, `buf[tops..]`, `buf[arena+16..+272]`, `out[BPAD..]` (bottom slots or lazy entries + `tby`), and `lz.nt[0..256]`, plus 431/431 end-to-end CRC & byte parity between shipped `Cells` and `LazyCells`.
- **Verdict (CONTAINER PASS; HOLD ON i9 UNTIL T97 REPORTS):**
  - Passes all frozen container gates with wide margin (`C1` portable scalar: `-17.1%` eager / `-23.2%` lazy combined `runs::front + slots` JCC-32B wall, `-22.5%` / `-36.9%` slots-only, `-27.1%` / `-28.4%` combined Ir, zero producer overhead, zero `vzeroupper`, zero extra memory).
  - **No i9 run queued:** single-thread whole-decode impact is `~2.4%–3.1%` on `Cells` and `~3.1%–3.7%` on `LazyCells`, and on 8–10T i9 `OpenCells` runs on most Wikidata blocks. Wait for T97's matched i9 phase table to determine whether `Cells`/`LazyCells` slot preparation accounts for enough actual i9 worker time to warrant porting `C1` into `src/cells.rs` / `src/cells_lazy.rs`.

## 7. Reproduction

```bash
cd research/synthesis/cells-slot-consumer-fastpath
cargo test
cargo build --release
./target/release/cells-slot-consumer-fastpath extract <windows-dir> /tmp/wikidata.bz2
./target/release/cells-slot-consumer-fastpath verify /tmp/wikidata.bz2
./target/release/cells-slot-consumer-fastpath census /tmp/wikidata.bz2
taskset -c 0 ./target/release/cells-slot-consumer-fastpath bench /tmp/wikidata.bz2 eager 11 warm
taskset -c 0 ./target/release/cells-slot-consumer-fastpath bench /tmp/wikidata.bz2 lazy 11 warm
```
