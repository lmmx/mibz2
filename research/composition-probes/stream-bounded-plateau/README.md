# Bounded Slab Recycling and Output Admission for `#4250`

Investigation: `decoder-composition--stream-bounded-plateau`  
Baselines:
- Published `0.5.43`: `93c87c84ec47616de57c64871d386157f8a5eba7` (`v0.5.43`)
- `#4250` combined candidate: `4442650caae1b53442e2e1899d1f19dc51461a7a`

## Summary
- **Root cause (Phase 1, `CENSUS.md`):** `#4250`'s +75–115 MiB long-stream RSS plateau on `text`/`records`/`random` at 10T (and +253–325 MiB at 20T) came from two recycling/admission defects that fed continuous cross-thread frees directly to glibc and ratcheted `M_MMAP_THRESHOLD` up to ~4.8 MiB:
  1. `release_segs_locked` called `Arc::try_unwrap(seg)` while a candidate/worker still held a reference, failing **459/459 (100%)** times on `records`, **340/340 (100%)** on `random`, and **127/207 (61%)** on `text` (`free_in = 0.0 MiB`, `fordblks = 61–158 MiB`).
  2. `can_claim_locked` ignored `Claimed` in-flight blocks, causing `ready_cap_peak` to overshoot `READY_BYTE_CAP` (12 MiB) up to 21.5–33.8 MiB and overflowing `free_out` (`150–222` cross-thread 0.9–1.1 MiB frees per run).
- **Mechanism (Phase 2, `ABLATIONS.md`):** Pure safe Rust (`#![forbid(unsafe_code)]`, `src/stream_composed.rs` only, zero `#4245` short-span owner cap, zero allocator changes, zero CPU identity):
  1. Leaf-mutex `SlabPool` with `impl Drop for Segment` (`MAX_FREE_IN = 6`, `MAX_FREE_IN_BYTES = 28 MiB`, `MAX_SLAB_CAP = MAX_STEADY_CHUNK + 4 MiB = 8 MiB`) plus `reserve_exact` on slab growth (avoids `Vec::resize` doubling 4.9 -> 9.8 MiB).
  2. Bounded `ready_bytes + in_flight_bytes` admission (`Slot::Claimed(est_bytes)` with clamped EMA; head block always claimable for ordered delivery; `ready_byte_cap = READY_BYTE_CAP.max(total_cores << 20)` and `min_active = total_cores.min(window)` so 1–20 workers and >1 MiB expanded blocks never starve; `was_capped` check in `publish()` preserves tiny-block wakeup coalescing) plus matched `free_out_cap = total_cores + 6`, `free_out_bytes_cap = (ready_byte_cap + 8 MiB).max(20 MiB)`.
- **Outcome (`RESULTS.md`):** Eliminates **100%** of input-slab drops (`segD: 127–459 -> 0`) and output-buffer drops (`outD: 150–222 -> 0`). In clean production builds (`slow_hash`), cuts 10T `VmHWM` by **−58.8 to −136.7 MiB** vs `#4250` on repeated long `text`/`records`/`random` (and **−13.6 to −72.5 MiB** on distinct members), holding every 10T corpus flat at **+14.6 to +48.4 MiB** over `0.5.43` (well below policy §2 rule 4's 64 MiB line), with **0.1–0.6 MiB** run-to-run spread. Preserves all `#4250` short-corpus gains in both Default (D) and JCC32 (J) layouts.
- **Not queued for i9.** Hardware validation and adoption remain subject to independent review and Louis's reserved owner decision on `#4250`.

## Files
- `CENSUS.md`, `census_baseline.jsonl`: Phase 1 live allocation/ownership census and glibc `mallinfo2` / `MALLOC_*` diagnostic controls.
- `ABLATIONS.md`, `census_abl{A,A2,A3,AB,C1,C2}.jsonl`: Phase 2 ablation progression.
- `RESULTS.md`, `long_3way.jsonl`, `short_{D,J}_t{1,2,4}_vs_{0543,4250}.jsonl`, `random_D_t4_recheck.jsonl`: Phase 3 clean 3-way validation.
- `stream_plateau_census.rs`: Census harness source (used with temporary `#[cfg(stream_census)]` hooks during Phase 1–2; hooks stripped from `src/`).
