# Frozen Performance-Model Analysis and Predictions (Base: `v0.5.42` `139e39d32`)

Frozen prior to implementing any candidate arm.

## 1. Exposed Latency Account on C4 Fresh Whole-Output (`v0.5.42` i9-10900K)

From `research/cost-map/calibrations/v0.5.42/calibration.json` (`whole`: `decode_parallel(10)` fresh output on Wikidata ×4, 103.97 ms wall, 1002.01 core-ms, 9.64× CPU/wall, 5.05 GHz) vs `one` (1T, 5.30 GHz):

| Stage | `one` (1T, 5.30 GHz) | `whole` C4 (10T, 5.05 GHz) | Cyc/unit 1T → 10T | Contention inflation | C4 core-ms (user / kernel) |
|---|---:|---:|---:|---:|---:|
| `wiring` | 0.5092 ns/m | 0.9152 ns/m | 2.70 → 4.62 | +71.2% | 97.29 / 0.04 |
| `chase_or_walk` | 1.0524 ns/m | 1.3050 ns/m | 5.58 → 6.59 | +18.1% | 138.73 / 40.93 |
| `spelling` | 1.1257 ns/m | 1.5763 ns/m | 5.97 → 7.96 | +33.4% | 167.57 / 169.73 |
| `crc` | 0.0455 ns/out | 0.0455 ns/out | 0.24 → 0.23 | -4.5% | 38.13 / 0.02 |

- `busy-neighbours` (`#4268`) established that 85–86% of the 10-core CPU rise (~14 ms of x4's 103 ms) comes from shared cache / memory contention across concurrent decoding cores.
- `c4-whole-service` (`880a799e`) established that unlike ordered streaming (`#4232`, <1% wall transfer), C4's independent writes expose **95–98%** of worker service reductions to wall time.
- Combined user `chase_or_walk + spelling` is **306.30 core-ms** (~31.8 ms wall equivalent at 9.64×).

## 2. Structural Census of Shipped `v0.5.42` C4 (`data/census-v0542.txt`)

- **Wikidata ×1** (232 Open rank blocks, `sum_m = 26,368,392`, `m` avg `113,657`, `edges` avg `444 KiB`, `codes` p50 `1,627` / max `3,624`, `avg_free = 28,020`, `slots_avg = 26.7 KiB`, `long_avg = 35.2 KiB`):
  - `bits`: `b16=0.2%`, `b17=70.5%`, `b18=29.2%` (99.7% already on 12-lane const-bits).
  - Edges: `49.75%` down (`y < x`), `50.25%` up (`y > x`); `81.47%` 1-byte literals, `12.09%` short inline, `6.44%` LONG; `0.03%` same 64B cache line.
  - `W=4`: 50.0% Direct, 50.0% Pending.
- **Distinct `c00`** (339 Open rank blocks, `sum_m = 70,799,844`, `m` avg `208,849`, `edges` avg `816 KiB`, `codes` p50 `3,103` / max `4,762`, `avg_free = 13,462`, `slots_avg = 47.9 KiB`):
  - `bits`: `b17=0.5%`, `b18=99.5%`.
  - Edges: `49.56%` down, `50.44%` up; `75.98%` literals, `19.27%` short inline, `4.74%` LONG.
  - `W=4`: **0.6% Direct, 99.4% Pending**!

## 3. Frozen Predictions by Lever

### Lever 1 — Step Compression (Single-Pass In-Place 32-bit `u32` Down-Only Contraction)
- **L1-A (`1-hop down u32 lit-lit`)**: Single ascending pass `x = 0..m` post-`Program::edit`, zero binary searches, zero 64-bit expansion (`links` stays `4*m` bytes), zero speller format change, zero new `unsafe`. Uses power-of-2 bitmask anchor guard `(y & mask_a) != 0` and lazily-cleared `[u16; 65536]` digram map (~643 pairs/block = +10 KiB in `slots`).
  - **Census visit & tape cut**: **-35.60%** on Wikidata, **-30.66%** on `distinct-c00`.
  - **Priced construction**: `4*m` sequential read + `0.405*m` independent band-monotonic reads `links[y]` + `0.356*m` sequential writes. Estimated cost: **1.5–2.5 cyc/m** (32–53 core-ms on x4 10T).
  - **Gross savings**: `-49.4` core-ms chase + `-36.9` core-ms short-spelling = **86.3 core-ms**.
  - **Frozen prediction (i9 10T)**: Net **+33 to +54 core-ms** (**-3.2% to -5.2% wall**, ~3.4–5.6 ms on Wikidata x4).
  - **Frozen prediction (4-vCPU VM)**: Because `links` fits better in VM L2 (1–2 MiB) than i9 L2 (256 KiB), construction is a larger share of chase on VM; predict **0.95–0.99× wall** if construction <= 2.5 cyc/m, or **>1.00×** if `links[y]` misses exceed ~4 cyc/m.
  - **Falsifier**: Measure construction vs chase+spell separately; STOP L1-A if construction exceeds chase+spell savings on VM AND Cachegrind 256 KiB L2 miss count does not drop materially.
- **L1-B (`1-hop down u32 short<=16` or multi-hop inline)**: Removes **43.1–48.6%** of visits, all fitting in `avg_free` slots, at higher dict growth (+35–99 KiB) and pair-hash cost. Test only if L1-A's construction exchange rate is favorable.

### Lever 2 — Interleaved Chains MLP & Anchor/Tail Cost
- **L2-A (Increase anchors `N=96 → 256/384`, `Q=16`, compact 256-code sub-pages)**:
  - **Census step cut**: `N=96,L=12,Q=32` wastes **21.66%** of chase steps (`29.71%` drain tail) on Wikidata and **20.64%** on `distinct-c00`. `N=256,L=12,Q=16` cuts chase steps **-12.49%** (`-11.99%` on `distinct-c00`); `N=384,L=12,Q=16` cuts **-14.33%** (`-14.57%` on `distinct-c00`).
  - **Priced cost**: `+160..288` anchor writes/restores + `trace_cycle` (<1.5 µs/block, ~0.8 core-ms on x4). Compact 256-code pages keep tape footprint equal/smaller than shipped 512/1024-code pages.
  - **Frozen prediction (i9 10T)**: Net **-15.8 to -18.5 core-ms** (**-1.5% to -1.9% wall** on Wikidata x4).
  - **Frozen prediction (4-vCPU VM)**: **0.975–0.992× wall** (`-1.5% to -2.5%` user CPU) on Wikidata x1/x4 and `distinct-c00`, with zero new `unsafe` and zero RSS regression.
- **L2-B (`L=16` const-bits scalar vs `L=12`)**:
  - Cuts steps **-31.4%** at `N=256`, but spills 4 lane states to L1d stack on 16-GPR x86-64 and may saturate Skylake's 10–12 LFBs.
  - **Frozen prediction**: Neutral or slight regression on L2-warm VM Wikidata x1; test explicitly on L2-pressured `distinct-c00` (816 KiB `edges`) and verify spill/instruction count before deciding.

### Lever 3 — Concurrent Working-Set Footprint & Locality
- **L3-A (Tighten `WINDOW_PER_WORKER` 4 → 2 + LIFO / worker-local `ready_finish` + tighter slab)**:
  - Halves peak concurrent pending `Program`s (~20 MiB → ~10 MiB at 10W) and reduces cross-core migration of hot `tape + slots`.
  - **Frozen prediction**: **-25 to -55 MiB RSS** at W=4/8; **0.97–0.995× wall** on `distinct-c00` and `wikidata-x4` at W=4/8 on VM (and **-2 to -4 ms wall** on 10T i9 L3-contended runs).
- **L3-B (L2-hot recycled direct-block code tape instead of `BackDirect` in fresh `dst` tail)**:
  - Eliminates double-touching ~230 KiB/block of `dst` tail (212 MB of redundant writes on x4) and eliminates `evacuate_to_edges_u16`, leaving `dst` written strictly once sequentially in `spell_direct_crc`.
  - **Frozen prediction**: **0.97–0.99× wall** on Direct-heavy regimes (`W=1, 2, 4` on `wikidata-x1/x4`), zero evacuation, lower user+sys CPU.

## 4. Frozen Hill-Climb Predictions (Post Initial L1/L2/L3 Screens)

After initial screens closed L1-A (`1.15–1.17×` STOP; `+14.8M Ir`, `+85.4K DLmr` vs `-118.2K` removed), closed L2-A (`Q=16` scalar write regression), and confirmed wins from L2-A2 (`N=192,Q=32,sub512`: `0.9854×` 7/7 W=1, `0.9905×` / `cpu_r=0.976` distinct-c00 W=4), L3-A (`0.9772×` 7/7 W=1, `-2.1..-3.6 MiB` RSS W=4), and L3-B (`-10.4K` L2 read misses, `0.9854×` W=1, `0.9911×` distinct-c00 W=1 despite an 8 KiB tail scalar-fallback bug in `spell_program_page` adding `+496K Ir`):

- **L2-B2 (`c4-l2n256`: `N=256, L=12, Q=32, SUB_CODES=256, DIRECT_CODES=256`)**:
  - Cuts total chase steps `-11.1%` (Wikidata) / `-10.7%` (`distinct-c00`) while keeping `write_u16_quantum32_fast` (`Q=32`) AND shrinking `Program::pages(m)` by **33 frames (66 KiB) per pending block** vs shipped `v0.5.42`.
  - **Frozen prediction**: Beats L2-A2 slightly (**0.980–0.988× wall**, `-2% to -3%` user CPU) and reduces W=4/8 RSS by ~3–8 MiB.
- **L2-D (`c4-l2drain`: Steady-state / active-lane-compacted drain split in `run_out_u16_const_bits`)**:
  - Removes `if part == N` in steady state (`next < N`) and compacts active lanes in drain (`K=12,8,4,1`), eliminating dead-lane loads/stores during drain.
  - **Frozen prediction**: Cuts `run_out_u16_const_bits` `Ir` by `-3% to -6%`, yielding **-0.3% to -1.0%** incremental wall/CPU improvement on top of `c4-l2n256` with zero extra L2 misses.
- **L2-C (`c4-l2c`: `L=16, N=256, Q=32`)**:
  - Spills 4 lane states to L1d stack on 16-GPR x86-64.
  - **Frozen prediction**: Confirm whether 16 lanes yields net gain on 816 KiB `distinct-c00` or regresses/stalls on GPR spills + LFB saturation (`>1.00×` on L2-warm Wikidata W=1).
- **L3-C (`c4-l3c`: Same-core immediate finish + LIFO `ready_finish` + shelf-pooled `direct_tape` chunked by 256 codes + early `edges` release to `shelf.links` before spelling)**:
  - Fixes L3-B's `+496K Ir` 8 KiB tail bug and eliminates per-worker RSS bloat (at most 1–2 pooled `direct_tape`s total), while returning 444–816 KiB `edges` to `shelf.links` immediately after `chase_pages`.
  - **Frozen prediction**: **0.970–0.985× wall** at W=1, **0.975–0.995× wall** at W=4 with **equal or lower RSS** than `v0.5.42` and `-11K+` L2 misses on `distinct-4blk` with zero `Ir` inflation.

## 5. 60-Minute Reassessment & Frozen Predictions (`L3-D`, `L2-D0`)

60-minute reassessment findings:
- `L2-C` (`L=16`): **STOP** (`1.045–1.049×`, 46 stack spills, `+2.04M` chase `Ir`, `+7.6K` L2 misses). `L=12` is the exact x86-64 GPR/LFB ceiling.
- `L2-B2` (`N=256, DIR=256, SUB=256`): **STOP** (`1.013–1.029×`, `+6.2K` L2 misses, `+4.1K` mispredicts from 2× page transitions).
- `L2-A2+D` (`N=192, DIR=512 + drain`): `N=192` adds `+5.4K` L2 read misses on `distinct-4blk` (192 vs 96 active tail pages), offsetting `c4-l2drain`'s `-280K Ir`.
- `COMBO1` (`L2-A2+D + L3-A`): `C4_WINDOW_PER_WORKER=2` starved workers on `distinct-c00` W=4 (`1.0593×` wall with `cpu_r=1.008`, 0/5 wins).
- `L3-C`: cut L2 misses `-10.5K` (`500.9K → 490.5K`) on `distinct-4blk`, but extra tape copy + `spell_program_page` added `+581K Ir` and `+1.7–1.9 MiB` RSS, netting neutral (`0.998–1.002×`).

Two clean mechanisms remain to test before locking the final confirmation candidate:

- **L3-D (`c4-l3d`: Early Plan Publication + Pre-Carved `dst` + Same-Core Immediate Finish + LIFO `ready_finish`, keeping `WINDOW_PER_WORKER=4`)**:
  - Breaks the 99.4% `Pending` domino effect on `distinct-c00` W=4 (and 50% `Pending` on `wikidata-x1/x4` W=4/8/10) by recording `Plan` in `st.known[i]` when `try_claim_dst(i)` misses `st.front`, allowing `drain_pending` to pre-carve `st.carved[i]` and advance `st.front` immediately without waiting for `i`'s `tape_in` chase. Subsequent blocks `i+1, i+2...` then claim `dst` directly, and block `i` spells into `st.carved[i]` immediately on the same core while its tape & dictionary are L2-hot.
  - **Frozen prediction**: Lifts `distinct-c00` W=4 Direct rate from `0.6%` to `>50%`, cuts W=4/8 RSS by **15–45 MiB** (eliminating parked `Pending` frame/program pileup), and delivers **0.95–0.985× wall** on `distinct-c00` W=4/8 and `wikidata-x1/x4` W=4/8 with **zero** starvation and **zero** new `unsafe`.
- **L2-D0 (`c4-l2drain` alone on shipped `N=96, L=12, Q=32, DIR=512`)**:
  - Eliminates dead-lane spinning during `N=96`'s 29.7% drain tail WITHOUT `N=192/256`'s `+5.4K–6.8K` L2 active-page miss penalty.
  - **Frozen prediction**: Cuts chase `Ir` by **-7% to -10%** (`-350K..-500K Ir`) with **zero** extra L2 misses, netting **0.985–0.995× wall** across W=1..8.


