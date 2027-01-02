# Phase 1 Live Allocation & Ownership Census

Date: 2027-01-02 (14:34–14:42 UTC)  
Baselines:
- `0.5.43`: `93c87c84ec47616de57c64871d386157f8a5eba7` (`v0.5.43`)
- `#4250` combined candidate: `4442650caae1b53442e2e1899d1f19dc51461a7a`

Tool: `examples/stream_plateau_census.rs` (custom `#[global_allocator]` wrapping `std::alloc::System`, size-bucketed alloc/dealloc/realloc counters, exact cross-thread dealloc tracking for allocations >= 64 KiB, glibc `mallinfo2()`, `/proc/self/status`, `/proc/self/smaps_rollup`, plus `#[cfg(stream_census)]` internal `ComposedStream` snapshots).  
Raw data: `census_baseline.jsonl`.  
Simulated topology: `Machine::of(W, 2, 20 << 20)` on a 4-CPU Xeon VM (2.0 GHz). Memory/ownership counts are exact; wall times on `W > 4` are oversubscribed and indicative only.

## 1. Key Findings

### Finding 1 (Primary Cause, ~50–105 MiB at 10T; ~111–153 MiB at 20T): 100% failed input-slab recycling causes cross-thread frees and glibc `M_MMAP_THRESHOLD` ratcheting

In `src/stream_composed.rs:409–418`, `recycle_seg_locked` attempts `Arc::try_unwrap(seg)` immediately after `st.segs.pop_front()`. On `records` and `random`, the last candidate's `Arc<Segment>` (popped into `job.seg` or a worker) is still live, so `Arc::try_unwrap` fails **every single time**.

| Case (10T unless noted) | `seg` fresh | `seg` recycled | `seg` fail_shared | Total slab bytes dropped to OS | Cross-thread frees `>=2 MiB` | `0.5.43` HWM (MiB) | `#4250` HWM (MiB) | `#4250` `fordblks` (MiB) | `#4250` `mmap256k` HWM (MiB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `text_rep100` (0 ms) | 128 | 80 | 127 | 299.6 MiB | 138 | 107.7 | 189.3 | 61.2 | 132.5 (**-56.8**) |
| `text_rep100` (3 ms) | 120 | 88 | 119 | 297.4 MiB | 124 | 104.9 | 176.4 | 65.3 | 130.4 (**-46.0**) |
| `records_rep100` (0 ms) | 459 | 0 | **459** | 2,024.8 MiB | 458 | 105.2 | 242.5 | 102.8 | 138.6 (**-103.9**) |
| `records_rep100` (3 ms) | 459 | 0 | **459** | 2,024.8 MiB | 458 | 106.7 | 241.4 | 106.4 | 140.8 (**-100.6**) |
| `random_rep100` (0 ms) | 340 | 0 | **340** | 1,482.3 MiB | 339 | 106.6 | 234.2 | 88.4 | 138.9 (**-95.3**) |
| `random_rep100` (3 ms) | 340 | 0 | **340** | 1,482.3 MiB | 339 | 102.5 | 231.4 | 95.5 | 137.0 (**-94.4**) |
| `records_rep50` (20T) | 230 | 0 | **230** | 1,021.0 MiB | 229 | 86.1 | 411.4 | 158.2 | — |
| `random_rep50` (20T) | 170 | 0 | **170** | 740 MiB | 169 | 85.3 | 350.4 | 111.0 | — |

Dropping 4.4 MiB `Segment` slabs cross-thread directly to glibc causes glibc's dynamic `M_MMAP_THRESHOLD` to ratchet up to ~4.8 MiB, trapping subsequent large allocations (both slabs and output buffers) inside per-thread glibc arena free lists (`fordblks` = 61–158 MiB). Notice `free_in` was **0.0 MiB** across the entire run on `records` and `random`.

Diagnostic allocator controls (identical binary, no code change):
- `MALLOC_ARENA_MAX=1` alone removes ~28–91 MiB (e.g. `records_rep100` 242.5 -> 151.3 MiB; `text_rep100` 189.3 -> 161.2 MiB).
- `MALLOC_MMAP_THRESHOLD_=262144` alone removes **46–104 MiB** and collapses `alloc_retention` (`VmRSS - live_alloc`) from **88–107 MiB** down to **0.0–3.5 MiB**.
- Adding `MALLOC_ARENA_MAX=1` on top of `mmap256k` gives no additional gain (132.8 vs 132.5, 140.2 vs 138.6, 135.5 vs 138.9 MiB).

### Finding 2 (Secondary Churn): Output-queue burst overshoot and `free_out` overflow drops

Because `can_claim_locked` checks `ahead < self.floor || st.ready_bytes < self.ready_byte_cap` without accounting for `Claimed` in-flight blocks:
- `ready_cap_peak` reaches **21.5–22.0 MiB** on `text` 10T, **33.8 MiB** on `text` 20T, and **16.4–18.2 MiB** on `records`/`random` 10T (above `READY_BYTE_CAP = 12 MiB`).
- When the caller drains those bursts, `free_out` overflows (`free_out_cap = total_cores + 2`, `free_out_bytes_cap = 16 MiB`), causing continuous cross-thread frees of `0.9–1.1 MiB` buffers straight to glibc:
  - `text_rep100`: `out_recycle_drop_count = 194` (`206.2 MiB`), `xf_cnt[512K..2M) = 282` (`296.1 MiB`).
  - `records_rep100`: `out_recycle_drop_count = 200` (`180.6 MiB`), `xf_cnt[512K..2M) = 175` (`159.5 MiB`).
  - `random_rep100`: `out_recycle_drop_count = 150` (`136.4 MiB`), `xf_cnt[512K..2M) = 137` (`124.5 MiB`).
  - `text_rep40_w20`: `out_recycle_drop_count = 222` (`231.7 MiB`), `xf_cnt[512K..2M) = 306` (`317.2 MiB`).

### Finding 3 (Real Owned Capacity, ~25–33 MiB at 10T; ~200+ MiB at 20T): Per-thread `Segmented` scratch across all `max_workers + 1` threads

Even with zero allocator retention (`mmap256k`), `#4250` remains ~25–33 MiB above `0.5.43` at 10T and ~250–325 MiB above at 20T:

| Case | `0.5.43` HWM | `#4250` (`mmap256k`) HWM | Active `owned_cap` | `segs` | `rdy + fout` | `Shelf` | `wdec + cdec` | `cands` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `text_rep100` (10T) | 107.7 | 132.5 | 168.6 | 6.3 | 20.2 | 3.4 | **137.4** (`fb=114.9`, `runs=14.6`, `ranks=2.3`) | 0.00 |
| `text_distinct` (10T) | 103.3 | — (`base` 133.8) | 119.1 | 4.2 | 14.6 | 2.9 | **97.1** (`fb=82.6`, `runs=11.9`) | 0.00 |
| `records_rep100` (10T) | 105.2 | 138.6 | 121.7 | 17.7 | 12.8 | 0.9 | **88.8** (`fb=79.0`, `ll=7.7`) | 0.00 |
| `records_distinct` (10T) | 112.1 | — (`base` 184.2) | 146.1 | 12.5 | 13.6 | 2.4 | **116.7** (`fb=107.1`, `ll=7.7`) | 0.00 |
| `random_rep100` (10T) | 106.6 | 138.9 | 126.4 | 17.6 | 16.3 | 6.9 | **84.9** (`fb=75.2`, `ll=7.7`) | 0.00 |
| `random_distinct` (10T) | 101.8 | — (`base` 195.4) | 123.4 | 13.6 | 11.8 | 1.7 | **94.6** (`fb=84.9`, `ll=7.7`) | 0.00 |
| `text_rep40` (20T) | 79.0 | — (`base` 332.1) | 306.5 | 8.4 | 22.9 | 6.4 | **266.5** (`fb=223.5`, `runs=29.3`) | 0.01 |
| `records_rep50` (20T) | 86.1 | — (`base` 411.4) | 219.6 | 13.3 | 16.4 | 13.3 | **174.9** (`fb=155.5`, `ll=16.3`) | 0.00 |

Why `fb` (`Segmented`) is 7.9–11.5 MiB/thread (vs expected ~4.5 MiB):
- `TVector`: ~3.43 MiB (`900_000 * 4` bytes).
- `SegScratch.bufs`: reserves `2 * n / ns + 64` per segment (~1.8 MiB) and doubles via `b.reserve(b.capacity())` whenever a random segment runs long, never shrinking. On `text`, it climbs to ~8.1 MiB per worker (`11.5 MiB` total including `TVector`).
- `0.5.43` at 10T runs `TRIMMED_WORKERS = 6` workers (6 × `fb`), whereas `#4250` runs `9` workers + `1` caller = **10** full `WorkerDec` instances (and **20** at 20T!).
- `cands`, `carry`, `seam`, `cur`, and `settled` are all negligible (<1 MiB combined).

### Separation of Tiers (Active Peak at 10T, Fast Consumer)

| Case | Logical live | Owned cap | Global live alloc | Alloc retention (`VmRSS - live`) | Peak `VmRSS` | `0.5.43` Peak `VmRSS` |
|---|---:|---:|---:|---:|---:|---:|
| `text_rep100` | 12.0 MiB | 157.0 MiB | 173.5 MiB | 9.8 MiB | 183.3 MiB | 108.1 MiB |
| `records_rep100` | 26.1 MiB | 121.1 MiB | 131.4 MiB | **102.8 MiB** | 234.2 MiB | 105.5 MiB |
| `random_rep100` | 16.5 MiB | 115.0 MiB | 128.5 MiB | **88.1 MiB** | 216.6 MiB | 107.0 MiB |

Note: On `text_rep100`, `owned_cap` (157–168 MiB) exceeds `live_alloc` delta slightly less than `fordblks` (61.2 MiB) because glibc retains the freed `out` and `Segment` buffers inside `arena` (`148.9 MiB`, `fordblks = 61.2 MiB`) while some `SegScratch.bufs` pages remain untouched.
