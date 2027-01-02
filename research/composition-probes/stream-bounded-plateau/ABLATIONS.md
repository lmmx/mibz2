# Ablations: Eliminating `#4250` Long-Stream RSS Plateau

Base: `4442650caae1b53442e2e1899d1f19dc51461a7a` (`#4250` combined candidate)  
Reference: `93c87c84ec47616de57c64871d386157f8a5eba7` (`v0.5.43`)  
All measurements below use `examples/stream_plateau_census.rs` on `Machine::of(W, 2, 20 << 20)` (4-CPU Xeon VM, 2.0 GHz). Raw JSONL files: `census_baseline.jsonl`, `census_ablA.jsonl`, `census_ablA2.jsonl`, `census_ablA3.jsonl`, `census_ablAB.jsonl`, `census_ablC1.jsonl`, `census_ablC2.jsonl`.

## Variants Tested

| Arm | Description |
|---|---|
| `base` (`4442650c`) | Unmodified `#4250` (`Arc::try_unwrap` slab recycle; `ready_bytes`-only claim gate; `free_out_cap = total_cores + 2`, `16 MiB`) |
| **A** | Leaf-mutex `SlabPool` + `impl Drop for Segment` (max 6 slabs, unlimited bytes, `cap <= MAX_STEADY_CHUNK + 1 MiB = 5 MiB`) |
| **A2** | A + raise `MAX_SLAB_CAP` to `MAX_STEADY_CHUNK + 4 MiB = 8 MiB` |
| **A3** | A2 + `reserve_exact` on slab growth (stops `Vec::resize` doubling 4.4–4.9 MiB -> 8.8–9.8 MiB) + `SlabPool(4, 16 MiB)` |
| **A3+B** | A3 + bounded `ready_bytes + in_flight_bytes` admission (`Slot::Claimed(est)`, head always claimable for ordered delivery) + `wake_after_locked` & `publish` wakeups + `free_out_cap = total_cores + 6`, `free_out_bytes_cap = 20 MiB` |
| **C1** (**selected**) | A3+B with `SlabPool(MAX_FREE_IN=6, 28 MiB)` (keeps `#4250`'s `MAX_STEADY_CHUNK = 4 MiB` and `HELD_HARD_CAP = 16 MiB`) |
| **C2** | A3+B with `MAX_STEADY_CHUNK = 2 MiB`, `HELD_HARD_CAP = 12 MiB`, `SlabPool(6, 20 MiB)` |

## Peak `VmHWM` (MiB) Across All Ablations

| Case | `0.5.43` | `base` | **A** | **A2** | **A3** | **A3+B** | **C1** | **C2** | `C1 - base` | `C1 - 0.5.43` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `text_rep100` (10T, 0 ms) | 107.7 | 189.3 | 165.0 | 167.0 | 160.8 | 126.8 | **127.2** | 127.7 | **-62.1** | **+19.5** |
| `text_rep100_slow3` (10T, 3 ms) | 104.9 | 176.4 | 132.5 | 131.0 | 132.0 | 122.4 | **122.4** | 124.1 | **-54.0** | **+17.5** |
| `text_distinct` (10T, 0 ms) | 103.3 | 133.8 | 133.5 | 129.9 | 125.3 | 118.8 | **118.9** | 120.1 | **-14.9** | **+15.6** |
| `records_rep100` (10T, 0 ms) | 105.2 | 242.5 | 172.3 | 164.9 | 163.8 | 150.0 | **141.1** | 135.3 | **-101.4** | **+35.9** |
| `records_rep100_slow3` (10T, 3 ms) | 106.7 | 241.4 | 167.0 | 170.1 | 148.1 | 141.0 | **141.0** | 134.8 | **-100.4** | **+34.3** |
| `records_distinct` (10T, 0 ms) | 112.1 | 184.2 | 174.6 | 163.5 | 146.7 | 139.1 | **137.4** | 136.1 | **-46.8** | **+25.3** |
| `random_rep100` (10T, 0 ms) | 106.6 | 234.2 | 214.6 | 199.0 | 156.0 | 150.3 | **137.8** | 133.5 | **-96.4** | **+31.2** |
| `random_rep100_slow3` (10T, 3 ms) | 102.5 | 231.4 | 203.8 | 210.6 | 146.7 | 140.4 | **137.9** | 133.1 | **-93.5** | **+35.4** |
| `random_distinct` (10T, 0 ms) | 101.8 | 195.4 | 158.6 | 147.8 | 142.9 | 143.9 | **139.5** | 133.8 | **-55.9** | **+37.7** |
| `pattern_gen` (10T, 0 ms) | 59.8 | 35.2 | 34.4 | 34.6 | 34.5 | 28.4 | **28.3** | 28.4 | **-6.9** | **-31.5** |
| `records_rep50_w4` (4T, 0 ms) | 81.0 | 103.2 | 73.8 | 77.4 | 70.7 | 70.2 | **71.3** | 69.6 | **-31.9** | **-9.7** |
| `records_rep50_w20` (20T, 0 ms) | 86.1 | 411.4 | 259.4 | 250.7 | 240.6 | 237.4 | **234.9** | 226.1 | **-176.5** | +148.8 |
| `text_rep40_w20` (20T, 0 ms) | 79.0 | 332.1 | 277.7 | 277.3 | 287.9 | 217.3 | **217.4** | 218.3 | **-114.7** | +138.4 |

## Recycle Drop Counts (`segD` / `outD`) — Root Cause Verification

| Case | `base` (`segD`/`outD`) | `A` | `A2` | `A3` | `A3+B` | **`C1`** | `C2` |
|---|---|---|---|---|---|---|---|
| `text_rep100` | 127 / 194 | 0 / 218 | 0 / 247 | 0 / 226 | 0 / 0 | **0 / 0** | 0 / 0 |
| `records_rep100` | 459 / 200 | 5 / 196 | 6 / 138 | 3 / 210 | 6 / 0 | **0 / 0** | 1 / 0 |
| `random_rep100` | 340 / 150 | 37 / 163 | 26 / 169 | 3 / 136 | 8 / 0 | **0 / 0** | 1 / 0 |
| `records_distinct` | 30 / 32 | 11 / 52 | 11 / 41 | 1 / 41 | 1 / 0 | **0 / 0** | 1 / 0 |
| `random_distinct` | 50 / 20 | 10 / 23 | 6 / 13 | 2 / 16 | 4 / 0 | **0 / 0** | 1 / 0 |
| `records_rep50_w20` | 230 / 8 | 9 / 10 | 3 / 15 | 2 / 12 | 3 / 0 | **0 / 0** | 1 / 0 |
| `text_rep40_w20` | 50 / 222 | 0 / 221 | 0 / 205 | 1 / 213 | 0 / 0 | **0 / 0** | 0 / 0 |

## Selection Rationale: C1 over C2
- **C1 achieves `segD = 0` AND `outD = 0` on all 13 cases** with 99.2–99.4% output buffer reuse (`15–16` total allocations over `1,800–2,700` blocks) and **0.0–3.2 MiB** active allocator retention at 10T (down from **88–107 MiB**).
- C2 saves an extra 4–6 MiB on `records`/`random` by halving `MAX_STEADY_CHUNK` to 2 MiB, but re-introduces `segD = 1` and increases seam crossings per pull on incompressible streams (`records_rep100` 11.54s -> 12.80s in the oversubscribed census run).
- C1 keeps `#4250`'s `MAX_STEADY_CHUNK = 4 MiB` and `HELD_HARD_CAP = 16 MiB` unchanged, making it the smallest, cleanest general fix (+124/−49 lines in `src/stream_composed.rs`, `#![forbid(unsafe_code)]`, zero `#4245` short-span owner cap, zero allocator tuning).
