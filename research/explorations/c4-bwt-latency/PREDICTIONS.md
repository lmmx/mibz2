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
