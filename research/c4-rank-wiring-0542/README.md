# C4 Fresh Whole-Output Rank-Construction & Wiring Investigation (`v0.5.42`)

- **Base commit:** `v0.5.42` (`139e39d32f452fc86df4fcc0b93f2b9b2301da32`)
- **Preserved exact STOP evidence pin:** `research/c4-rank-wiring-0542@7e4bb089d541ece62638f52d36c8358015aa152a` (kept untouched)
- **Independently reviewable handoff branch:** `research/c4-rank-wiring-a0-b-c2-handoff` (atomic single-file commits for `A0`, `B`, and `C2` on top of `origin/master`, plus this evidence and census bundle)
- **Operation & storage-lifetime census (for the new inverse-BWT dependency investigation):** [`CENSUS.md`](CENSUS.md) and machine-readable [`census.json`](census.json)
- **Disposition:** **STOP** further candidate search under this investigation; **preserve** `A0`, `B`, and `C2` as individually ablatable, zero-`unsafe` trims to compose with a future stronger C4 candidate. **No dedicated i9 workstation slot** for the modeled sub-1% (`~0.3–0.8%`) gain.
- **Safety:** Zero new `unsafe` (`git diff origin/master -- src/` touches only pure-safe code in `src/open/endpoint/out_scratch_flat/retained.rs` (`#![forbid(unsafe_code)]`), `src/open/outq.rs` (`#![forbid(unsafe_code)]`), and safe `begin_inline_reset` / `seal` code in `src/open/endpoint/out_scratch_flat.rs`; 0 lines mentioning `unsafe` added or modified).

> **Epistemic caveat:** The failed transformations below (`G_ONLY` strip-splitting, full `G ∩ I` gap-splitting, and `FnMut` `wire_with` slow-path outlining) falsify those specific mechanisms and expose the strip-coalescing hazard of pre-elimination strip splitting. **They do not prove larger safe algorithmic gains impossible.**

---

## 1. Individually Ablatable Safe Commits (`A0`, `B`, `C2`)

Each improvement lives in its own single-file commit on `research/c4-rank-wiring-a0-b-c2-handoff` with zero cross-file coupling so any subset (`{A0}`, `{B}`, `{C2}`, or compositions) can be cherry-picked, reverted, or factored alongside a future stronger C4 candidate:

| ID | Commit (on handoff branch) | File (`unsafe` status) | Mechanism | Isolated Callgrind Delta (`2T, L2=256 KiB`) |
|---|---|---|---|---|
| **A0** | `f06083f48` | `src/open/endpoint/out_scratch_flat/retained.rs` (`#![forbid(unsafe_code)]`) | Pack `image` from 16 B → 8 B (`hdr[..2*ns]`, ~26 KiB/blk L1d-resident), move `pairs` from cold arena tail to `hdr[2*ns..]`, const-specialize `Images<COMPACT>` / `Project<COMPACT>` | `wiki-w00` `project_gaps` self Ir **`-119.5k` (`-1.3%`)**, self L2m **`-9,690` (`-19.9%`)** (`image` scatter L2mw `18,884 → 9,430`) |
| **B** | `f05a4a6d3` | `src/open/endpoint/out_scratch_flat.rs` (pure safe region) | Truncate static `0..256` slots in `begin_inline_reset`, specialize `!collect_flags && !long_table.is_empty()` `seal` (`node_word == 0` fast path, zero-mul literal `raw_mass`), inline tape-side long dedup (`long_hash_tape_plus_byte` + `seal_long_word_into_dict`) | `wiki-w00` `seal` self Ir **`-97.5k` (`-3.7%`)**, self Bcm **`-5,761` (`-14.1%`)**; `begin_inline_reset` `-24.1k Ir` / `-1,486 L2mw` |
| **C2** | `ca432ef9f` | `src/open/outq.rs` (`#![forbid(unsafe_code)]`) | Remove `#[cold]` from `wire_fwd_slow` (36.1%–44.1% of wired rows) while keeping `#[inline(never)]`, and inline chunk refill | `WIRE ALL`: **`-37.9k Ir` / `-280 Bcm` / `-417 L2m`** (`wiki-w00`); **`-172.6k Ir` (`-1.7%`) / `-448 Bcm` / `-57 L2m`** (`distinct-40blk`) |

---

## 2. Frozen Predictions vs Observed Results & Negative Ablations

| Mechanism | Frozen Prediction | Observed Callgrind (`wiki-w00`, 2T, L2=256 KiB) | Verdict |
|---|---|---|---|
| **A (`G_ONLY` strip-projection + zero `pairs`)** | Eliminate 100% of `ELIM_WX0` (`-15.1%` steps, `-28k` Bcm), cut `project_gaps` L2m | `elim` `if wx==0` Bcm `27.9k → 0`, **but** pre-splitting strips broke downstream width-coalescing: tape concats jumped `+22.7k` (`+13.8%`), `put_cold_bm8` `+4.9%`, `elim` Ir `+373k`; streaming `strips_raw` added `+20.8k` Bcm in `project_gaps`; net `+5.44M Ir` | **REJECTED** |
| **A1 (Full `G ∩ I` gap-only merge, no strip splits)** | Recover missed partial `G ∩ I` overlaps without fragmenting strips | Zero extra tape concats (`put_cold_bm8` `+0`), `elim` `-265k Ir` & `-12.9k Bcm`, **but** gap splitting in `project_gaps` cost `+2.4M Ir` (~7× more cycles than saved in `elim`) | **REJECTED** |
| **C (`FnMut` `ReaderOf::wire_with` inline slow path)** | Vectorize 36–44% boundary-crossing rows in AVX2 with zero `vzeroupper` | LLVM outlined the `FnMut` closure into a per-band function call (`+517k Ir`, `+3.9k Bcm`, `+2.6%` wall regression) | **REJECTED** |
| **A0 + B + C2** | Trim L1d/L2 scatter traffic, seal branches/copies, and `-Oz` cold codegen on boundary-crossing wiring | Strict dominance on `distinct-40blk` (`-325.1k Ir`, `-6,397 Bcm`, `-7,222 L2m`); `-5,925 Bcm` / `-10,233 L2m` on `wiki-w00` | **PRESERVED (sub-1%, compose later)** |

Full physical core-ms decomposition, exact Wikidata x1 operation census (232 Open blocks), and buffer storage-lifetime table are in [`CENSUS.md`](CENSUS.md) and [`census.json`](census.json).

---

## 3. Deterministic Callgrind Before vs After (`A0 + B + C2` vs `v0.5.42`, 2T, L2=256 KiB)

### `wiki-w00.bz2` (22 Open blocks)
| Group | Base Ir | Cand Ir | dIr | Base Bcm | Cand Bcm | dBcm | Base L2m | Cand L2m | dL2m |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `proj+seal+ind` | 20,157,072 | 20,419,359 | +262,287 | 131,826 | 125,287 | **-6,539** | 94,258 | 84,575 | **-9,683** |
| `elim_bm8_avx2` | 18,980,417 | 18,980,417 | 0 | 160,410 | 160,238 | -172 | 20,278 | 20,105 | -173 |
| `put_cold_bm8` | 1,998,058 | 1,998,058 | 0 | 13,235 | 13,344 | +109 | 30,952 | 30,883 | -69 |
| `Project::{g,i}` | 788,783 | 802,772 | +13,989 | 18,547 | 19,504 | +957 | 248 | 357 | +109 |
| `WIRE ALL` | 5,281,340 | 5,243,432 | **-37,908** | 69,112 | 68,832 | **-280** | 190,041 | 189,624 | **-417** |
| **RANK+WIRE SUBTOTAL** | **47,205,670** | **47,444,038** | **+238,368** | **393,130** | **387,205** | **-5,925** | **335,777** | **325,544** | **-10,233** |

### `distinct-40blk.bz2` (40 distinct Wikipedia blocks)
| Group | Base Ir | Cand Ir | dIr | Base Bcm | Cand Bcm | dBcm | Base L2m | Cand L2m | dL2m |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `proj+seal+ind` | 22,023,669 | 21,867,398 | **-156,271** | 128,176 | 121,920 | **-6,256** | 98,272 | 91,157 | **-7,115** |
| `elim_bm8_avx2` | 20,280,787 | 20,280,787 | 0 | 187,616 | 187,267 | -349 | 21,111 | 21,032 | -79 |
| `put_cold_bm8` | 1,535,665 | 1,535,665 | 0 | 9,910 | 10,006 | +96 | 22,707 | 22,703 | -4 |
| `Project::{g,i}` | 674,375 | 678,097 | +3,722 | 17,349 | 17,909 | +560 | 195 | 228 | +33 |
| `WIRE ALL` | 9,986,284 | 9,813,688 | **-172,596** | 119,950 | 119,502 | **-448** | 423,724 | 423,667 | **-57** |
| **RANK+WIRE SUBTOTAL** | **54,500,780** | **54,175,635** | **-325,145** | **463,001** | **456,604** | **-6,397** | **566,009** | **558,787** | **-7,222** |

---

## 4. Interleaved Paired Default (`D`) & JCC32 (`J`) Benchmarks & RSS

Measured on 4-core Intel Xeon @ 2.00 GHz (shared VM; ±5% noise on short workloads) using [`bench_dj.py`](bench_dj.py) against matched `v0.5.42` release builds (`D` = default, `J` = `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), with FNV-1a verification strictly outside `Instant::now()`. Raw data: [`paired_dj_raw.jsonl`](paired_dj_raw.jsonl) and [`paired_dj_summary.tsv`](paired_dj_summary.tsv).

| Corpus | Workers | Layout | Base Med (ms) | Cand Med (ms) | Paired GM Ratio `[95% CI]` | Peak RSS Ratio | Hash Parity |
|---|---:|---|---:|---:|---|---:|---|
| `wikidata.bz2` | 1 | D / J | 762.54 / 787.90 | 745.61 / 775.95 | `1.004 [0.958,1.057]` / `0.998 [0.947,1.058]` | 1.000 / 0.995 | EXACT |
| `wikidata.bz2` | 2 | D / J | 280.92 / 276.70 | 281.68 / 266.02 | `1.031 [0.963,1.096]` / `0.986 [0.931,1.051]` | 1.003 / 0.999 | EXACT |
| `wikidata.bz2` | 4 | D / J | 161.23 / 167.94 | 165.52 / 176.05 | `0.993 [0.936,1.057]` / `1.014 [0.974,1.059]` | 1.003 / 1.005 | EXACT |
| `wikidata.bz2` | 10 | D / J | 200.66 / 200.20 | 210.48 / 201.83 | `1.027 [0.975,1.088]` / `1.019 [0.943,1.103]` | 1.004 / 1.006 | EXACT |
| `wikidata-x4.bz2` | 4 | D / J | 650.23 / 610.52 | 631.24 / 596.55 | `0.942 [0.871,1.012]` / `0.949 [0.906,0.992]` | 0.999 / 0.999 | EXACT |
| `wikidata-x4.bz2` | 10 | D / J | 668.19 / 627.35 | 667.36 / 659.00 | `0.953 [0.842,1.038]` / `1.028 [0.972,1.079]` | 0.999 / 1.000 | EXACT |
| `wikidata-distinct.bz2` | 4 | D / J | 3723.38 / 3593.03 | 3651.63 / 3466.50 | `1.006 [0.972,1.076]` / `0.976 [0.956,1.008]` | 1.001 / 1.000 | EXACT |
| `distinct-40blk.bz2` | 4 | D / J | 52.66 / 58.48 | 55.77 / 56.66 | `1.078 [1.009,1.157]` / `0.994 [0.896,1.108]` | 1.000 / 1.010 | EXACT |
| Breadth (`text`, `records`, `random`, `pattern`, `onebyte`, `runs`) | 4 | D / J | see TSV | see TSV | all CIs straddle `1.00` (JCC32 median 0.80–1.03) | 0.949–1.041 | 12/12 EXACT |

**Modeled i9-10900K Impact:** Based on deterministic Callgrind deltas (`-0.6%` to `-1.5%` Bcm and `-1.3%` to `-3.0%` L2m in rank+wiring, `-325k Ir` on `distinct-40blk`), modeled i9-10900K impact on Wikidata ×4 (10T) is **`~0.3%–0.8%` (`~3–8` core-ms)** — **no dedicated i9 queue slot**; hold for composition with a future stronger C4 candidate.

---

## 5. Verification Checklist

- **Zero new `unsafe`:** `git diff origin/master -- src/ | grep -E "^\+.*unsafe"` → 0 matches.
- **Individual commit verification:** `A0` (`f06083f48`), `B` (`f05a4a6d3`), and `C2` (`ca432ef9f`) each passed `cargo fmt --check` and targeted unit tests individually.
- **Combined test suite:** `cargo test --lib` (410/410), integration tests (`decode`, `read_api`, `pipelined`, `in_place`, `service_default`, `admission`, `kernel_routes`: 47/47), `cargo clippy --lib --example fresh_call -- -D warnings` (0 warnings), `cargo check --all-features --lib` (pass).
- **Worker counts (`1, 2, 4, 8, 10, 20`):** 36/36 exact hash matches vs `v0.5.42` across `wikidata`, `distinct-40blk`, `text`, `runs`, `onebyte`, `random`.
- **Malformed inputs:** 10 malformed cases × 4 worker counts (`1, 2, 4, 10`) = 40/40 exact return-code and error-variant parity vs `v0.5.42`.
- **Memory guard:** `RLIMIT_AS = 512 MiB` on `wikidata.bz2` (`w=4`) passes identically to `v0.5.42`; peak RSS across all 28 D/J cells is `0.949×–1.041×` (`0.999×–1.006×` on Wikidata / Wikidata-x4 / Wikidata-distinct).
