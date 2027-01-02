# Smallest Measurable 6-Component Performance Interface (v3)

This interface separates the six physical costs that `v2` (`NOT_SUPPORTED`, preserved untouched) conflated across workloads, consumers, and concurrency regimes. It is implemented in [`interface.py`](interface.py) and consumed by [`models_v3.py`](models_v3.py).

## Why `v2` Failed to Transfer

`v2`'s errors were **structural transfer failures**, not curve-fitting residuals:

1. **Missing `src/open.rs` route admission (`H3` −54% wall / −67% CPU, `H1 text8` 40.6% MAPE):** `v2` only checked `m > 0.27*n` and missed `r/n < 1/64`, `r/n >= 0.21`, and `n < 65_536`. Every non-Wikidata `H3` corpus (`pattern`, `pattern-gen`, `records`, `random`, `text`, `runs`, `onebyte`) and every `text8` block actually ran `bwt::Segmented`, not `OpenCells`.
2. **Missing RLE1 expansion (`runs` 40x, `onebyte` 50x):** `v2` priced `rle1` strictly by `n` or `quads`, ignoring `out - n` expanded bytes.
3. **Missing physical core-count time-sharing & mis-tagged pinning (`H4_low_1_4t` 32.9% MAPE):** `stream` spawns `workers + 2` OS threads (3 at 1T, 4 at 2T), and `v2` allowed all OS threads to advance at `1.0x` even when pinned to 1 or 2 cores. `release-in-memory` 1..10T are pinned (`par_fused` uses `threads - 1` background workers + caller).
4. **Conflated consumer demand (`H5 consume+100us`, `#4271`/`#4289` false positive):** `v2` priced full-byte hashing at `72 ms/GB` instead of `~110–138 ms/GB` (measured directly in `wait-reasons` `hash - ends`), making worker cuts look exposed when the caller thread actually serialized the call.
5. **Missing `whole::assemble` parallel first-touch (`H4_whole` 24.9% MAPE):** `decode_parallel` 1..10T pinned uses `StreamDecoder` + `whole::assemble` with `copiers(20) = 4` copiers faulting fresh 4 KiB pages (`~340 ms/GB` CPU), not a single consumer thread copying at `0.16 ns/B`.

## The Six Orthogonal Components

| # | Component | Exact Observable / Equation | Minimal Identifying Micro-Probe |
|---|---|---|---|
| 1 | **Worker service by exact `src/open.rs` route** | `route_of(b) ∈ {open_outright, open_dense, seg_refused, seg_runs, seg_col}`. `Open`: de-inflated `v0.5.43` stage prices; `F_live = 4.5m + 16*strips + 0.36 MiB + min(out, 0.9 MiB)`. `Segmented`: `c_seg_base * n + c_seg_walk * records + c_seg_crc * out + within_cap(seg_refused) + W_rle1`; `F_live = 4.0n + 0.512 MiB + min(out, 0.9 MiB)`. | One sparse `Segmented` file (`r/n < 0.01`, e.g. `pattern-gen`), one high-`r` `Segmented` file (`r/n ~ 1.0`, e.g. `records`/`random`), and one `Open` file (`x1`/`x4`). |
| 2 | **Ordered delivery & physical core sharing** | Exact `window`, `ready_cap` (`12 MiB` stream, `32 MiB` pool), `driver` handover (`0.017 ns/B` stream, `0.060 ns/B` pool). When runnable threads `n_act > avail_cores`, each thread advances at `core_share = avail_cores / n_act` and excess time is booked to `wait_parts["cpu_runqueue"]`. | One `ends`-sink call on `stream` vs `pool` at pinned `1T, 2T, 10T`. |
| 3 | **Actual caller byte-touch demand** | Priced separately: `none` (`0`), `ends` (`handover` only, zero DRAM eviction penalty), `hash` (`c_hash_l3_ms_per_gb + (1 - p_L3(t)) * c_hash_dram_extra_ms_per_gb * bw_q_factor`), `paced` (`+ consume_us`). | Paired `ends` vs `hash` vs `slow_hash` on identical compressed input at fixed `window` and `window x4`. |
| 4 | **Copying (`Read` vs `lent`)** | `inmem_lent`: `0`. `inmem_read`: caller charges `c_read_copy_ms_per_gb + (1 - p_L3(t)) * c_read_copy_dram_extra_ms_per_gb`, plus `+1.0 * out` write-allocate DRAM traffic and `+1.8 MiB` WS. | Paired `inmem_lent` vs `inmem_read` at `2T` (hidden/shared) and `10T` (caller-exposed). |
| 5 | **RLE1 expansion & refusal** | `W_rle1(b) = c_rle1_expand_ns_per_b * max(0, out - n) + c_rle1_quad_ns * quads`. Exact `within_cap` refusal probe charged only on `seg_refused` blocks. | One high-expansion file (`runs` 40x or `onebyte` 50x) at `2T`. |
| 6 | **First-touch (fresh pages vs reused buffers)** | `whole` (`stream`+`whole::assemble` across `copiers(cpus)` or `direct` across workers): `c_first_touch_ms_per_gb` + `0.65 * out` write-allocate DRAM traffic. Reused pool buffers (`inmem_lent`/`inmem_read`/`stream`): `0`. | Paired `whole` vs `stream (sink=ends)` on identical input at `2T` and `10T`. |

## Conservation Laws

Every `v3` simulation enforces three exact invariants (tolerance `1e-4` ms):

1. `useful_work_ms + exposed_stall_ms == total_cpu_ms`
2. `total_cpu_ms + queue_wait_ms == os_threads * wall_ms` (where `cpu_runqueue` wait captures `(n_active_all - avail_cores) * dt` whenever runnable threads exceed available cores)
3. `raw_mem_latency_ms == hidden_latency_ms + exposed_mem_stall_ms`

## Measurement-Kind Separation

All records remain strictly tagged as one of:
- `PHYSICAL_I9`: archived physical i9-10900K measurements (`bench/release-*`, `research/` verdicts)
- `VM_MEASURED`: controlled 4-vCPU Xeon KVM devbox probes (cannot separate L3 vs DRAM under KVM noise)
- `SIMULATOR_CACHEGRIND`: deterministic instruction/cache counts (never reported as wall time)

`#4271` / `#4289` is explicitly marked `is_blind_test: false, role: "KNOWN_DIAGNOSTIC"`.
