# Cutting Branch Misprediction in Open's Induction and Spelling Hot Loops

*19 December 2026. Claim `branch-misprediction` (owner direction from `#3718`, `research/explorations/stage-counters-i9/readback/report-smt.md`). Standalone copied-kernel screens on all 233 Open Wikidata blocks (`2,668,970` Narrow elimination steps; `26,567,581` spelling codes, `209.69 MB`), layered strictly on top of `elimination-chain-production` (`#3724`, `V6`) and `hot-loop-chain-spelling` (`#3721`, `P6`/`T5`). Measured on a 4-vCPU Intel Xeon @ 2.00 GHz (Skylake-SP, family 6 model 85), `rustc 1.99.1`, `valgrind --tool=callgrind --branch-sim=yes`. Zero `src/` edits.*

## 1. Motivation from the i9 Stage Counters (`#3718`)

In `bench-stage-counters-i9` (`research/explorations/stage-counters-i9/readback/report-smt.md`, SMT-corrected Top-Down L1):

- **`induction`** accounts for **15.0% of 1T cycles** (24.7% of 10T-stream worker instructions) and loses **27.9% of pipeline slots at 1T (27.4% at 10T stream) to Bad Speculation**, with `14.43` branch misses per kB of output (`2.79%` miss rate) at IPC `2.67`.
- **`spelling`** accounts for **13.3% of 1T cycles** (and `spell_settle` is **25.7%** of 10T-stream worker cycles) and loses **35.0% of slots at 1T (25.8% at 10T stream) to Bad Speculation**, with `15.63` branch misses per kB (`5.72%` miss rate) at IPC `2.19`.

Both stages are retiring-capable and branch-bound rather than memory-bound. Rather than duplicating `elimination-chain-production` (`#3724`, `V6`) or `hot-loop-chain-spelling` (`#3721`, `P6`/`P7`/`T5`), every variant here is measured strictly against **both** the verbatim safe baseline (`A`, `P0`, `T0`) **and** the existing keeper (`V6`, `P6`, `T5`) so only genuinely additive wins advance to `i9-kernel-bench` (`#3729`).

## 2. Per-Branch Attribution (233 Open Wikidata Blocks)

### 2.1 Induction (`eliminate_v6`, `2,668,970` steps)

Exact branch outcome census (`results/elim_census.txt`) and Callgrind `--branch-sim=yes` attribution on `V6` (`4,704,986` total mispredicts, `1,151,189` indirect branches across 2 passes):

| Branch in `V6` | Dynamic frequency | Callgrind `Bcm` share | Key structural fact |
|---|---:|---:|---|
| `aw < bw` / `aw > bw` / `aw == bw` | `23.68%` / `39.34%` / `36.98%` | **46.02%** (`22.40%` + `23.62%`) | Sticky Markov transitions (`gt->gt` 65.7%, `eq->eq` 61.5%, `lt->lt` 52.8%); `V6` tests the *rarest* branch (`aw < bw`, 23.7%) first. |
| `wx == 0` / `wy == 0` | `27.24%` / `11.02%` (`38.26%` empty) | **33.66%** (`20.97%` + `12.69%`) | Two separate unpredictable zero checks on every step. |
| `put_slow_val` (`(m \| n) > 16`) + `std::ptr::copy` | `11.07%` (`295,367` calls!) | **19.80%** (`14.78%` slow + `5.02%` guard) | `11.1%` of steps are NOT cold; libc `memmove` adds `1.15M` indirect jumps and length-dispatch mispredicts. |
| `ny != 0` / `nx != 0` / `ny0 != 0` | `0.00%` zero | `0.34%` (`5.3M` `Bc`) | Dead sentinel guards; writing node 0's `prev` is harmless because loop exit restores `prev16(0, 0..2)`. |
| `x == y` | `0.00%` (`0` steps) | `0.00%` | Never taken on Wikidata. |

### 2.2 Spelling (`P6` / `T5`, `26,567,581` codes, `1,708,051` `LONG` words)

Exact census (`results/spell_census.txt`) and Callgrind `--branch-sim=yes` on `P6` (`7,882,005` total mispredicts) and `T5` (`7,604,675`):

- **Code/pair mix:** `LONG` rate is `6.43%` per code (`1,708,051 / 26,567,581`). Pairing 2x raises the pair failure rate to **`10.86%`** (`SS 89.14%`, `SL 4.44%`, `LS 4.43%`, `LL 1.99%`) and introduces a **50/50 `l0 != LONG` branch** on every `LONG` pair (`4.44%` vs `6.42%`).
- **`LONG` length distribution (`0` words `< 16`):**
  - `16..=32`: **27.30%** (`466,310`)
  - `33..=64`: **33.98%** (`580,356`) — **61.28% of all `LONG` words are `<= 64` bytes**
  - `65..=128`: **15.38%** (`262,655`) — **76.66% are `<= 128` bytes**
  - `129..=256`: **14.26%** (`243,515`)
  - `> 256`: **9.09%** (`155,215`)
- **Where `P6` mispredicts:** `~38.8%` of all `P6` mispredicts (`3,054,521` of `7,882,005`) sit *inside* `copy_long_avx2_inline` (`if len >= 32`: `9.81%`, `while i + 64 <= len`: `25.02%`, `if i + 32 <= len`: `3.92%`), and the remaining `~61%` sit in the 2x `((l0 | l1) & 0x80) == 0` guard plus the 50/50 `l0 != LONG` select.

## 3. What Worked, What Failed, and Why

A single microarchitectural rule governed both kernels: **never put `cmov` or extra memory traffic on a speculative loop-carried address dependency chain; instead, eliminate off-critical-path length-dispatch branches, indirect `memmove` calls, and double-wide failure guards.**

### 3.1 Induction (`elim-branch`, 21 interleaved rotated rounds, 233/233 exact)

| Arm | Mechanism (layered on `V6`) | Default med ms (`vs V6` / `vs A`) | JCC32 med ms (`vs V6` / `vs A`) | Callgrind `Bcm` (`vs V6`) | Verdict |
|---|---|---:|---:|---:|---|
| `A` | Verbatim safe copy | `61.10` (`1.553x` / `1.000x`) | `53.61` (`1.468x` / `1.000x`) | — | Baseline |
| `V6` | `#3724` production keeper | `39.21` (`1.000x` / `0.644x`) | `37.18` (`1.000x` / `0.681x`) | `4,704,986` (`0.0%`) | Keeper base |
| **`BM8`** | **AVX2 32B inline `put` (`(m\|n)<=32`) + inline non-overlapping AVX2 `put_slow` + sentinel store elim** | **`33.19` (`0.8632x` / `0.5558x`)** | **`33.40` (`0.8953x` / `0.6116x`)** | **`3,695,293` (`-21.5%`)** | **KEEP** |
| **`BM13`** | `BM8` + frequency-ordered `aw > bw` -> `aw == bw` -> `aw < bw` | **`36.13` (`0.9301x` / `0.5902x`)** | **`33.82` (`0.9200x` / `0.6379x`)** | — | **KEEP** |
| `BM12` | `BM8` + single combined empty-word check `(wx==0)\|(wy==0)` | `37.49` (`0.9519x` / `0.6109x`) | `33.39` (`0.9003x` / `0.6122x`) | — | KEEP / i9 |
| `BM11` | `BM8` + combined empty-word + frequency order | `40.05` (`1.0298x` / `0.6546x`) | **`32.71` (`0.8795x` / `0.6063x`)** | `4,195,422` (`-10.8%`) | i9 check |
| `BM1`–`BM6` | `cmov` collapse of `aw<bw`/`aw>bw`/`aw==bw` (15-round screen) | `1.046x`–`1.330x` vs `V6` | `1.101x`–`1.335x` vs `V6` | — | **KILL** |
| `BM7`/`BM9`/`BM10` | Speculative unconditional 16B/32B stores when `wx==0` or `wy==0` | `0.933x`–`0.977x` vs `V6` | `0.982x`–`1.039x` vs `V6` | `4,795,278` (`+1.9%`) | **KILL** |

**Why `BM8` wins so decisively (`-13.7%` default / `-10.5%` jcc32 on top of `V6`, `21/21` rounds in `jcc32`, zero JCC fragility):**
1. Because the tape already carries `>= 32 B` trailing slack past `limit`, widening the inline fast path from `16 B` (two SSE2 loads/stores) to `32 B` (two AVX2 `_mm256_loadu/storeu` loads/stores) costs the **same 4 memory ops** while cutting `put_slow` calls by **41%** (`295,367 -> 173,999`).
2. Replacing `std::ptr::copy` (`memmove`) inside `put_slow` with an inline non-overlapping AVX2 32B copy eliminates **`1,146,484` indirect branches (`-99.6%`)** and cuts total Callgrind mispredicts by **-21.5%** (`-1,009,693`) and instructions by **-4.2%** (`-21.2M` Ir).
3. Unconditional `set_prev16(nl, side, short)` writes harmlessly to sentinel node `0` when `nl == 0` (restored once at loop exit), removing `5.3M` dead branches from the BPU.

**Why `BM1`–`BM6` (`cmov` on `aw`/`bw`) failed:** `cmov` serializes the address of the next node (`prev16(short, side)`) behind the `aw.cmp(bw)` result, destroying OoO speculation on the sticky `gt`/`eq`/`lt` branches. **Why `BM7`/`BM9`/`BM10` failed:** `wx == 0` or `wy == 0` occurs on `38.3%` of steps; speculative 32B stores saturate Skylake's single Port 4 store port.

### 3.2 Spelling (`spell-branch`, 21 interleaved rotated rounds, 233/233 exact)

**Track P (`Program::spell`, `209,691,304 B`):**

| Arm | Mechanism (layered on `P6`) | Default med ms (`vs P6` / `vs P0`) | JCC32 med ms (`vs P6` / `vs P0`) | Callgrind `Bcm` (`vs P6`) | Verdict |
|---|---|---:|---:|---:|---|
| `P0` | Verbatim safe copy | `100.29` (`1.290x` / `1.000x`) | `89.15` (`1.143x` / `1.000x`) | — | Baseline |
| `P6` | `#3721` keeper (2x + AVX2 32B/64B) | `78.09` (`1.000x` / `0.775x`) | `76.98` (`1.000x` / `0.875x`) | `7,882,005` (`0.0%`) | Keeper base |
| **`PB6`** | **1x loop (`6.43%` LONG, zero `l0!=LONG`) + branchless `16..=64` 4x16B + 64B-stepped `>64`** | **`74.56` (`0.9480x` / `0.7394x`)** | **`70.50` (`0.9086x` / `0.8092x`)** | **`6,075,776` (`-22.9%`)** | **KEEP** |
| **`PB8`** | **`PB6` + branchless `65..=128` 4x32B (`76.7%` of LONGs loop-free)** | **`75.53` (`0.9420x` / `0.7452x`)** | **`70.64` (`0.9118x` / `0.7953x`)** | **`6,095,629` (`-22.7%`)** | **KEEP** |
| `PB5` | 1x loop + 32B-stepped `copy_long_avx2_br` | `75.29` (`0.9648x` / `0.7491x`) | `71.59` (`0.9300x` / `0.8126x`) | `7,248,172` (`-8.0%`) | Subsumed by PB6 |
| `PB1`/`PB7`/`PB9` | 2x loop + branchless `l0!=LONG` + `br`/`bl64`/`bl128` | `0.986x`–`1.016x` vs `P6` | `0.964x`–`0.982x` vs `P6` | `7,267,634` (`-7.8%`) | Subsumed by PB6 |
| `PB2`/`PB3`/`PB4` | Two-pass page-batched branchless dispatch (15-round screen) | `1.296x`–`1.954x` vs `P6` | `1.282x`–`1.933x` vs `P6` | — | **KILL** |

**Track T (`out_tail_tour`, `209,697,662 B`):**

| Arm | Mechanism (layered on `T5`) | Default med ms (`vs T5` / `vs T0`) | JCC32 med ms (`vs T5` / `vs T0`) | Callgrind `Bcm` (`vs T5`) | Verdict |
|---|---|---:|---:|---:|---|
| `T0` | Verbatim copy | `88.93` (`1.188x` / `1.000x`) | `81.92` (`1.099x` / `1.000x`) | — | Baseline |
| `T5` | `#3721` keeper (2x + AVX2 32B/64B) | `74.68` (`1.000x` / `0.841x`) | `74.04` (`1.000x` / `0.910x`) | `7,604,675` (`0.0%`) | Keeper base |
| `TB6` | 1x loop + branchless `<=64` + 64B-stepped `>64` | `93.34` (`1.2621x`, JCC cliff) | **`72.59` (`0.9683x` / `0.8845x`)** | **`5,724,069` (`-24.7%`)** | i9 check |
| `TB7` | 2x branchless `l0!=LONG` + branchless `<=64` + 64B-stepped | `77.31` (`1.0282x`) | **`73.01` (`0.9730x` / `0.8873x`)** | **`5,760,592` (`-24.2%`)** | i9 check |
| `TB8` | 1x loop + branchless `<=64` + `65..=128` + 64B-stepped | **`75.47` (`0.9869x` / `0.8472x`)** | **`72.99` (`0.9843x` / `0.8988x`)** | **`5,787,697` (`-23.9%`)** | i9 check |
| `TB2`/`TB3`/`TB4` | Two-pass page-batched branchless dispatch (15-round screen) | `1.294x`–`1.908x` vs `T5` | `1.391x`–`2.025x` vs `T5` | — | **KILL** |

**Why `PB6` / `PB8` win (`-5.2%` to `-9.1%` additive over `P6`, `-22.9%` Callgrind mispredicts, `2.97 GB/s`):**
1. Going from 2x back to 1x halves the per-iteration `LONG` branch failure rate (`10.86% -> 6.43%`) and eliminates the 50/50 `l0 != LONG` branch completely (`-8.0%` mispredicts alone in `PB5`).
2. `copy_long_avx2_bl64` handles every `16 <= len <= 64` (**61.3%** of all `LONG` words) with **zero branches** using 4 overlapping 16B XMM loads/stores (`a = (len - 16).min(16)`, offsets `0`, `a`, `len - 16 - a`, `len - 16`, all 4 loads issued before all 4 stores so zero STLF), and handles `> 64` with a single 64B-stepped loop + 64B tail — cutting an additional **-15% of total spelling mispredicts** (`-22.9%` combined on Track P, `-24.7%` on Track T).

**Why two-pass page-batched dispatch (`PB2`–`PB4`, `TB2`–`TB4`) failed:** extracting `(start, end)` via `_mm_cvtsi128_si64` (`movq` XMM->GPR, 3-cycle cross-domain latency) and writing `(dst_p, raw)` to the stack on all `26.57M` codes added ~4 cycles/code to the serial `dst_p` dependency chain for the `93.6%` short codes, dwarfing the saved `1.71M` `LONG` mispredicts.

## 4. Whole-Decode Impact Estimate & Coordination

- **Coordination with `#3724` (`elimination-chain-production`, `V6`):** `BM8` is a tiny, orthogonal upgrade on top of `V6` inside `eliminate_narrow` (runtime-dispatched `k.avx2` for the 32B inline concat + inline AVX2 `put_slow`, keeping `V6`'s 16B SSE2 path as portable fallback, plus sentinel store elimination). On the `15%` 1T induction share (after `V6`'s ~30% step cut, `~10.5%` remaining), `BM8`'s `-10.5% to -13.7%` additive cut projects **`~1.1–1.4%` additional whole-decode gain** on top of `#3724` (`~4.5–5.0%` combined with `V6`).
- **Coordination with `#3721` (`hot-loop-chain-spelling-production`, `P6`/`T5`):** `PB6`/`PB8` and `TB6`/`TB7`/`TB8` replace only the loop unroll factor (`2x -> 1x` on Track P) and the `copy_long_avx2_inline` helper (`copy_long_avx2_bl64` / `bl128`) inside the unified spelling leaf planned by `hot-loop-chain-spelling-production`. On `13.3%` 1T / `18.6%` 10T-direct spelling share, `PB6`'s `-5.2% to -9.1%` additive cut over `P6` projects **`~0.8–1.5%` additional whole-decode gain** on top of `#3721`.

## 5. Frozen `i9-kernel-bench` Confirmation Protocol

Both `elim-branch` and `spell-branch` implement `KERNEL_BENCH_COUNTER_ARM` + `KbPerfCtl` FIFO hooks and match `bench/coop_kernel_bench.py`'s exact `elim-screen` / `spell-screen` parser contracts. Once `i9-kernel-bench`'s current validation batch finishes (`origin/evidence` `13ce00549`, started 12:52Z), queue one `<10m` `bench-i9-kernel-bench` batch pinned to this branch with:

- **Target 1 (`elim-branch`, `kind: "elim-screen"`):** `baseline: "V6"`, `variants: ["A", "V6", "BM8", "BM11", "BM13"]`.
- **Target 2 (`spell-branch`, `kind: "spell-screen"`):**
  - Track P: `baseline: "P6"`, `variants: ["P0", "P6", "PB6", "PB8"]`
  - Track T: `baseline: "T5"`, `variants: ["T0", "T5", "TB6", "TB7", "TB8"]`
- **Decision rule (frozen before i9 execution):** Every variant must pass 233/233 Open Wikidata exactness in both `default` and `jcc32`. Advance to production track (amending or following `#3724` and `hot-loop-chain-spelling-production`) if paired median vs the existing keeper (`V6` / `P6` / `T5`) is `<= 0.96` (`>= 4%` additive gain) in both builds on the physical i9-10900K with `branch-misses` and Top-Down `BadSpec%` falling in the expected direction.

## Readback, 23 December 2026

[The verified grid and structural account](../../research/explorations/branch-misprediction/SPELL-TAIL.md)
compare the two recorded criteria. BM11 and PB6 clear both. An exact
first-return count explains why the PB8 128-byte threshold has
different source-level costs across blocks. The [checker](../../research/explorations/branch-misprediction/validate.py)
also reconciles the three published Wikidata LONG totals.
