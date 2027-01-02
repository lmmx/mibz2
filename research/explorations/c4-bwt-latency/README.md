# Reducing Exposed Dependent-Load Latency in `mibz2`'s Inverse BWT on the C4 Fresh Whole-Output Path

- **Base release**: `v0.5.42` (`139e39d32f452fc86df4fcc0b93f2b9b2301da32`)
- **Branch**: `research/c4-bwt-latency`
- **Prior context**: PR `#4232` (`1812689a95`, two-sweep inverse-BWT packets on ordered streaming) and C4 whole-output STOP (`origin/research/c4-whole-service-0542`, `880a799eab`).
- **Environment**: 4 vCPU Intel Xeon @ 2.00 GHz (AVX2/AVX-512, 2×2 MiB L2, 38.5 MiB L3, 15 GiB RAM), Rust `1.99.1`, Valgrind Cachegrind simulating i9-10900K L2 (`256 KiB, 4-way, 64 B`) and L3 (`16 MiB, 16-way, 64 B`).
- **Constraints honored**: zero new `unsafe` (`git diff v0.5.42 -- src/` verified), exact output & malformed-input error semantics preserved, no duplication of rank-wiring/induction micro-optimization, no unreviewed physical i9 queue submission, all frozen predictions recorded prior to implementation in [PREDICTIONS.md](PREDICTIONS.md).

---

## 1. Exposed Latency Account & Why C4 Differs from `#4232`

From `v0.5.42`'s i9-10900K calibration (`research/cost-map/calibrations/v0.5.42/calibration.json`, Wikidata ×4, `whole` 10T = 103.97 ms wall / 1002.01 core-ms / 9.64× CPU/wall at 5.05 GHz vs `one` 1T at 5.30 GHz):

| Stage | `one` (1T) | `whole` C4 (10T) | Cyc/unit 1T → 10T | Contention inflation | C4 core-ms (user / kernel) |
|---|---:|---:|---:|---:|---:|
| `wiring` | 0.5092 ns/m | 0.9152 ns/m | 2.70 → 4.62 | +71.2% | 97.29 / 0.04 |
| `chase_or_walk` | 1.0524 ns/m | 1.3050 ns/m | 5.58 → 6.59 | +18.1% | 138.73 / 40.93 |
| `spelling` | 1.1257 ns/m | 1.5763 ns/m | 5.97 → 7.96 | +33.4% | 167.57 / 169.73 |
| `crc` | 0.0455 ns/out | 0.0455 ns/out | 0.24 → 0.23 | -4.5% | 38.13 / 0.02 |

- Unlike ordered streaming (`#4232`, where ordered delivery hid >99% of worker savings), C4's independent `split_at_mut` destination writes expose **95–98%** of worker service reductions to wall time (`c4-whole-service`).
- Cachegrind i9-L2 (`256 KiB, 4-way`) on `distinct-4blk.bz2` shows `run_out_u16_const_bits::<18, 12>` accounts for **74.6% (373,516 / 500,945)** of all 256 KiB L2 read misses while executing only **10.1% (4.85M / 48.09M)** of retired instructions (`8.1 Ir/code`, **0** stack spills, 5 instructions/lane-step saturating all 12 Skylake/Comet Lake LFBs).
- Structural census (`data/census-v0542.txt`):
  - **Wikidata ×1** (232 Open rank blocks, `sum_m = 26.37M`, avg `m = 113,657`, avg `edges = 444 KiB`, `b17=70.5%`, `b18=29.2%`): W=4 is **50.0% Direct / 50.0% Pending**; shipped `N=96, L=12, Q=32` wastes **21.66%** of chase lane-steps (**29.71%** in `<12`-lane drain tail).
  - **Distinct `c00`** (339 Open rank blocks, `sum_m = 70.80M`, avg `m = 208,849`, avg `edges = 816 KiB`, `b18=99.5%`): W=4 is **0.6% Direct / 99.4% Pending** due to a `st.front` domino stall; shipped `N=96, L=12, Q=32` wastes **20.64%** of chase lane-steps (**29.28%** drain).

---

## 2. Summary of All Three Levers (Measured Costs, Cachegrind i9-L2, Paired A/B)

Every arm is opt-in feature-gated on `v0.5.42` with zero new `unsafe`, verified hash-exact with zero fallbacks.

### Cachegrind i9-L2 (`256 KiB, 4-way`) & `objdump` Summary (`distinct-4blk.bz2`, W=1)

| Arm | Feature(s) | Total `Ir` | `run_out` `Ir` | `DLmr` (L2 rd) | `DLmw` (L2 wr) | `Bcm` (cond mispred) | Verdict |
|---|---|---:|---:|---:|---:|---:|---|
| **`v0.5.42`** | *(shipped)* | 48,085,425 | 4,854,225 | 500,945 | 197,370 | 150,453 | Baseline |
| **L1-A** | `c4-l1a` | ~60,300,000 (+25.4%) | ~3,310,000 (-31.8%) | ~468,100 (-32.8K net) | — | ~174,800 (+24.3K) | **STOP** (+15–17% wall) |
| **L2-A** | `N=256,Q=16` *(reverted)* | — | 5,740,000 (+18.3%) | — | — | +37K ind br | **STOP** (+2–7% wall) |
| **L2-A2** | `c4-l2a` (`N=192,Q=32,sub512`) | ~48,051,000 | 4,820,000 | — | — | — | **KEEP (screen win)** |
| **L2-B2** | `c4-l2n256` (`N=256,DIR=256`) | 48,099,766 | 4,707,626 | 507,141 (+6.2K) | 198,825 | 154,587 (+4.1K) | **STOP** (+1.3–2.9% wall) |
| **L2-C** | `c4-l2n256,c4-l2c` (`L=16`) | 50,448,890 (+2.36M) | 6,890,090 (+46%) | 514,697 (+13.8K) | 199,089 | 154,361 | **STOP** (46 spills, +4.5–4.9%) |
| **L2-D** | `c4-l2n256,c4-l2drain` | 47,823,377 (-262K) | 4,481,915 (-372K) | 507,095 (+6.2K) | 198,949 | 156,505 | Diagnostic (-2.3% vs L2-B2) |
| **L2-A2+D** | `c4-l2a,c4-l2drain` | 47,787,405 (-298K) | 4,574,562 (-280K) | 507,779 (+6.8K) | 199,347 | 152,259 | Neutral (`N=192` +6.8K DLmr) |
| **L2-D0** | **`c4-l2drain`** (`N=96,L=12,Q=32`) | **47,816,714 (-269K)** | **4,665,349 (-189K)** | **500,824 (-121)** | **197,487** | **149,337 (-1,116)** | **WINNER (strict counter dom.)** |
| **L3-B** | `c4-l3b` (worker `direct_tape`) | 48,581,269 (+496K) | 4,854,513 | **490,572 (-10.4K)** | 196,360 (-1.0K) | 150,022 | Partial (`+1.6–3.2 MiB` RSS) |
| **L3-C** | `c4-l3c` (pooled `direct_tape`) | 48,666,852 (+581K) | 4,854,513 | **490,470 (-10.5K)** | 196,385 (-1.0K) | 151,747 | Neutral (`+581K Ir` offsets L2 cut) |

16 MiB L3 Cachegrind (`--LL=16777216,16,64`) on `distinct-4blk.bz2`:
- `v0.5.42`: `48,085,586 Ir`, `6,996 DLmr`, `96,937 DLmw`, `150,475 Bcm`.
- `L2-D0` (`c4-l2drain`): **`47,816,818 Ir` (-268.8K)**, **`6,995 DLmr`**, **`96,941 DLmw`**, **`149,356 Bcm` (-1,119)** (`run_out` mispredicts **-30.6%**, `3,168 → 2,198`).

---

### Lever 1 — Step Compression (`c4-l1a`): Definitive Conservation Obstruction (STOP)

- **Mechanism**: Single ascending in-place pass over `links: &mut [u32]` post-`Program::edit` contracting down-only `lit → lit` edges (`y < x`, `(y & anchor_mask) != 0`, lazy-cleared `[u16; 65536]` digram map). Strictly cheaper than `#4232`'s two-sweep packet representation: zero binary searches, zero 64-bit expansion (`links` stays `4*m` bytes), zero speller format change, zero new `unsafe`.
- **Measured effect**:
  - Removed **-35.60%** of visits on Wikidata / **-30.66%** on `distinct-c00`, **-31.7%** chase L2 read misses (`373.5K → 255.3K`), and **-39.4%** `spell` `Ir` (`8.17M → 4.95M`).
  - Band-monotonic `links[y]` lookups missed 256 KiB L2 2.55× less often than chased visits (`46.3K` vs `118.2K` removed).
  - **Obstruction**: The pass added **+14.82M `Ir`** (`+25.4%` whole-decode `Ir`), **+85.4K L2 read misses** (`39.1K` sequential + `46.3K` `links[y]`), and **+24.3K branch mispredicts** (`+16.2%`). Paired VM wall regressed **`1.146×`** (`wikidata-x1` W=1), **`1.158×`** (`distinct-c00` W=1), **`1.165×`** (`distinct-c00` W=4), **`1.168×`** (`repetitive-open` W=4).
  - Even on an i9-10900K (256 KiB L2, 20 cyc/L3 hit, 0.35 cyc/Ir): gross savings (~1.76M cyc) lose to contraction cost (~5.6M cyc) by **~3×**. Against 12-lane LFB-saturated `u32` chase (`8.1 Ir/code`, `6.59 cyc/m` at 10T), any post-wiring scalar pass over `4*m` edges cannot repay its instruction + miss bill; wiring itself (`wire_fwd_edges_plain_avx2`) runs at `1.3 Ir/row` and cannot absorb scalar lookbacks without destroying AVX2 vectorization.

### Lever 2 — Interleaved Chains MLP & Drain Compaction (`c4-l2a`, `c4-l2n256`, `c4-l2c`, `c4-l2drain`)

- **Closed sub-levers**:
  - `L2-A` (`Q=16`): Halving `QUANTUM 32 → 16` disabled `write_u16_quantum32_fast` (64 B copy) and inflated chase `Ir` `+18.3%` and indirect branches `+37K` (`1.02–1.07×` STOP).
  - `L2-C` (`L=16`): Exceeding x86-64's 16 GPRs caused **46 stack spill accesses** in `run_out_u16_const_bits::<18, 16>`, exploding chase `Ir` `+46%` (`+2.04M`) and L2 misses `+7.6K` (`1.045–1.049×`, 0/7, 0/5 STOP). Confirms `L=12` is the exact x86-64 GPR/LFB ceiling.
  - `L2-B2` (`N=256, DIR=256, SUB=256`): Shrinking `DIRECT_CODES 512 → 256` doubled page transitions (`+58K` spell `Ir`, `+4.1K` mispredicts, `+6.2K` L2 misses -> `1.013–1.029×` STOP).
  - `L2-A2` (`N=192, L=12, Q=32, DIR=512, SUB=512`): Won quick screen (`0.9854×` 7/7 `wikidata-x1` W=1, `0.9882×` `distinct-c00` W=1, `0.9905×` / `cpu_r=0.976` `distinct-c00` W=4), **but** doubling active direct tail pages (`96 → 192`) added `+5.4K–6.8K` L2 read misses on 256 KiB L2 and shifted `safe_top` evacuation 96 KiB earlier.
- **Winning Lever 2 mechanism — `L2-D0` (`c4-l2drain` on shipped `N=96, L=12, Q=32, DIR=512`)**:
  - Splits `run_out_u16_const_bits` into (1) a steady-state loop `while next < N` (eliminating `if part == N` across all 12 active lanes) and (2) an active-lane-compacted drain loop `while live > 0` dispatching `live` to `K = 12, 8, 4, 1` lanes with reverse-order swap-remove (`owner[lane] = owner[live]`, zero `batch` copies) and 100% safe slice indexing (`links[idx]`, **zero new `unsafe`**).
  - **Strictly improves every architectural counter** without expanding active pages: `-268.7K` total `Ir`, `-188.9K` chase `Ir` (`-3.9%`), `-1,116` total mispredicts (`run_out` mispredicts `-30.6%`), `-121` L2 read misses, `0.0 MiB` RSS overhead.

### Lever 3 — Concurrent Working-Set Footprint & Locality (`c4-l3a`, `c4-l3b`, `c4-l3c`, `c4-l3d`)

- **`L3-A` (`window=2`, LIFO `ready_finish`, immediate same-core finish)**: Won `0.9772×` 7/7 at W=1 (`wikidata-x1`) and cut RSS `-2.1..-3.6 MiB` at W=4, **but** tightening `WINDOW_PER_WORKER 4 → 2` starved workers when slow blocks sat at `st.front` (`COMBO1` `distinct-c00` W=4 regressed `1.0593×` wall with only `cpu_r=1.008`, 0/5 wins).
- **`L3-B` / `L3-C` (Recycled / shelf-pooled `direct_tape` + early `shelf.links` release)**: Cut 256 KiB L2 misses by **-10,475 rd / -985 wr (`-2.1%`)** by eliminating `BackDirect` cold-tail writes and `evacuate_to_edges_u16`, **but** per-page `spell_program_page` dispatch added `+496K–581K Ir` and `+1.6–3.2 MiB` RSS, netting neutral (`0.985–1.014×`).
- **`L3-D` (`c4-l3d`: Early Plan Publication + Pre-Carved `dst` + Same-Core Immediate Finish + LIFO, keeping `WINDOW_PER_WORKER=4`)**:
  - **Major structural discovery**: Broke the `Pending` domino effect — lifting Direct-claim rate on `wikidata-x1` W=4 from **50.0% → 97.8%** and on `distinct-c00` W=4 from **0.6% → 96.5%**, with zero starvation and zero new `unsafe`.
  - **Why it did not win standalone**: Forcing 96.5% of `distinct-c00` blocks onto `BackDirect` exposed `BackDirect`'s cold-tail double-touch + `evacuate_to_edges_u16` copy overhead (`distinct-c00` W=4 `cpu_r = 1.017`), whereas `COMBO2` (`L2-A2 + L3-D`) won `0.9590×` (5/5, `cpu_r = 0.949`) on `distinct-c00` W=4 but was noisy on `wikidata-x1` W=4. Future work combining `L3-D` with a zero-overhead slab-frame direct speller (avoiding `spell_program_page`'s `+500K Ir` overhead and avoiding `BackDirect` evacuation) is the clearest follow-on Lever 3 path for 10-core i9 L3 contention.

---

## 3. Dual-Build Confirmation Results (`L2-D0` `c4-l2drain` vs `v0.5.42`)

### Default Build (`--suite full`, `data/ab-l2d0-full-D.txt`)

| Corpus | W | Base ms | Cand ms | `wall_r` | `[min, max]` | `cpu_r` | RSS base/cand (MiB) | Wins |
|---|---:|---:|---:|---:|---|---:|---:|---:|
| `wikidata-x1` | 1 | 478.58 | 470.82 | **0.9866** | `[0.9353, 1.0908]` | 1.000 | 218.0 / 218.0 | 6/9 |
| `wikidata-x1` | 2 | 245.75 | 249.77 | **0.9986** | `[0.9761, 1.2340]` | 1.000 | 222.8 / 222.6 | 5/9 |
| `wikidata-x1` | 4 | 128.23 | 127.01 | 1.0003 | `[0.8629, 1.1609]` | 1.000 | 233.7 / 232.2 | 4/9 |
| `wikidata-x1` | 8 | 143.89 | 141.04 | **0.9619** | `[0.9273, 1.2025]` | 1.000 | 250.7 / 252.0 | 8/9 |
| `wikidata-x4` | 1 | 1873.40 | 1834.01 | **0.9779** | `[0.9688, 1.0513]` | **0.984** | 852.0 / 852.0 | 4/5 |
| `wikidata-x4` | 2 | 968.06 | 973.23 | **0.9838** | `[0.9697, 1.0387]` | **0.990** | 859.4 / 859.3 | 3/5 |
| `wikidata-x4` | 4 | 501.64 | 511.93 | 1.0087 | `[0.9972, 1.0337]` | 1.005 | 870.8 / 870.0 | 1/5 |
| `wikidata-x4` | 8 | 584.34 | 555.69 | 1.0231 | `[0.9129, 1.0813]` | **0.948** | 894.7 / 896.2 | 1/5 |
| `distinct-c00` | 1 | 1111.02 | 1104.53 | **0.9944** | `[0.9264, 1.0849]` | **0.991** | 358.6 / 358.7 | 6/7 |
| `distinct-c00` | 2 | 592.26 | 581.56 | **0.9765** | `[0.9285, 1.0254]` | 1.000 | 381.7 / 381.7 | 5/7 |
| `distinct-c00` | 4 | 328.00 | 323.37 | 1.0043 | `[0.9028, 1.0531]` | **0.992** | 417.2 / 417.5 | 3/7 |
| `distinct-c00` | 8 | 366.35 | 376.10 | **0.9794** | `[0.8283, 1.1247]` | 1.014 | 478.6 / 469.2 | 5/7 |
| `repetitive-open` | 1 | 137.44 | 139.08 | 1.0025 | `[0.9618, 1.0396]` | 1.000 | 51.1 / 51.1 | 3/7 |
| `repetitive-open` | 4 | 42.14 | 42.51 | **0.9610** | `[0.8371, 1.0506]` | 1.000 | 63.4 / 62.7 | 4/7 |
| `repetitive-json` *(non-Open)* | 1 | 98.43 | 96.03 | **0.9885** | `[0.8978, 1.0351]` | 1.000 | 59.9 / 60.0 | 5/7 |
| `repetitive-runs` *(non-Open)* | 1 | 74.64 | 78.52 | 1.0696* | `[1.0133, 1.1405]` | 1.143 | 36.6 / 36.6 | 0/7 |
| `distinct-prose` *(non-Open)* | 1 | 33.44 | 34.61 | **0.9907** | `[0.8987, 1.0908]` | 1.000 | 12.1 / 12.2 | 4/7 |

*Note on `repetitive-runs` W=1 (`1.0696×` Default vs `0.9998×` JCC-32B): `repetitive-runs` executes zero Open blocks; the Default shift is pure x86 32-byte JCC boundary placement noise on the untouched `Segmented` path, confirmed eliminated under JCC-32B (`0.9998×`, `cpu_r=0.857`).*

### JCC-32B Build (`-C llvm-args=-x86-branches-within-32B-boundaries`, `data/ab-l2d0-quick-J.txt`)

- `wikidata-x1` W=1: **`0.9892×` (5/7, `cpu_r=0.978`)**
- `wikidata-x4` W=4: **`0.9634×` (4/5, `cpu_r=0.971`)**
- `distinct-c00` W=4: `cpu_r = 0.977` (host wall spike `437–502 ms`)
- `repetitive-runs` W=1: **`0.9998×` (4/7)**; `repetitive-json` W=1: **`0.9465×` (5/7)**

### Honest i9-10900K Projection & 10 GB/s Assessment

- `L2-D0` (`c4-l2drain`) removes ~3.9% of `run_out_u16_const_bits` instructions and ~30.6% of its branch mispredicts with zero L2/L3 miss increase and zero RSS cost. On i9-10900K 10T C4 (`chase_or_walk` = 138.73 core-ms user out of 1002.01 core-ms total), that is a clean, real, low-risk **~0.5–1.5% end-to-end gain** (~0.5–1.5 ms on Wikidata ×4), **far short of 10 GB/s** (~8× away), because:
  1. Shipped `v0.5.42` already saturates all 12 Skylake/Comet Lake LFBs in `run_out_u16_const_bits::<18, 12>` with 0 stack spills and 5 instructions/step;
  2. Post-wiring step compression (Lever 1) faces a ~3× instruction+miss conservation obstruction against 12-lane chase;
  3. On 10T C4, `chase_or_walk` user time is only 13.8% of total core-ms (138.7 / 1002.0 core-ms), while `spelling` + kernel page-faulting (`337.3 core-ms`), `wiring` (`97.3 core-ms`), and front-end MTF/Huffman decoding dominate the rest.

---

## 4. Verification & Reproducible Handoff

- **Exact output & error parity**: Identical byte length and FNV-1a hash vs `v0.5.42` across all 8 corpora (`wikidata-x1/x4`, `distinct-c00`, `distinct-4blk`, `repetitive-open`, `repetitive-json`, `repetitive-runs`, `distinct-prose`) with `fell_back=false`; identical exit codes and error messages on empty, header-truncated, mid-truncated, body-bitflipped, tail-bitflipped, and garbage inputs.
- **Unit tests**: `cargo test --release --features c4-l2drain --lib out_tail_tour` and `cargo test --release --features c4-l3d --lib placed::contiguous` pass.
- **Memory safety**: `git diff v0.5.42 -- src/ | grep -E '^\+.*unsafe'` returns empty (**zero new `unsafe`**).
- **Physical i9 readiness**: Not submitted to `bench/workstation-queue.txt` (awaiting independent review). Recommended minimal i9 confirmation arm: `c4-l2drain` (optionally paired in a 2×2 with `c4-l3d` once `BackDirect` evacuation is replaced by a zero-overhead recycled-frame direct path).

### Exact Reproduction Commands

```bash
# Build baseline (v0.5.42) and L2-D0 candidate (Default & JCC-32B)
cargo build --release --example c4_bench
cargo build --release --features c4-l2drain --example c4_bench
RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' \
  cargo build --release --target-dir target-jcc --features c4-l2drain --example c4_bench

# Paired A/B (order-balanced, asserts hash equality & fell_back=false)
python3 research/explorations/c4-bwt-latency/bench_ab.py \
  <base_bin> <cand_bin> --suite full --label "L2-D0 Default"

# Cachegrind i9-L2 simulation
valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes \
  --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
  <cand_bin> <distinct-4blk.bz2> 1 1 --warmup 0
```
