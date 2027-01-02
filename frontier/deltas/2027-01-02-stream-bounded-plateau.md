claim: decoder-composition--stream-bounded-plateau
by: antigravity
outcome: partial
evidence: research/composition-probes/stream-bounded-plateau/RESULTS.md, research/composition-probes/stream-bounded-plateau/CENSUS.md, research/composition-probes/stream-bounded-plateau/ABLATIONS.md

**What changed:** Fixed `#4250` (`4442650caae1b53442e2e1899d1f19dc51461a7a`)'s +75–115 MiB long-stream RSS plateau on `text`/`records`/`random` via two general `#![forbid(unsafe_code)]` mechanisms in `src/stream_composed.rs` (zero `#4245` short-span owner cap, zero allocator changes, zero CPU identity):
1. Leaf-mutex `SlabPool` with `impl Drop for Segment` (`MAX_FREE_IN = 6`, `MAX_FREE_IN_BYTES = 28 MiB`, `MAX_SLAB_CAP = MAX_STEADY_CHUNK + 4 MiB`) + `reserve_exact` on slab growth. Fixes 100% failed `Arc::try_unwrap` recycling on `records` (459/459) and `random` (340/340) and 61% on `text` (127/207) that dropped 4.4–8.8 MiB slabs cross-thread straight to glibc and ratcheted `M_MMAP_THRESHOLD` up to ~4.8 MiB.
2. Bounded `ready_bytes + in_flight_bytes` admission (`Slot::Claimed(est_bytes)` with clamped EMA; head always claimable for ordered delivery; `ready_byte_cap = READY_BYTE_CAP.max(total_cores << 20)` and `min_active = total_cores.min(window)` for 1–20 worker liveness; `was_capped` check in `publish()` preserving tiny-block wakeup coalescing) plus matched `free_out_cap = total_cores + 6`, `free_out_bytes_cap = (ready_byte_cap + 8 MiB).max(20 MiB)`. Eliminates all 150–222 output-buffer overflow drops per run (`segD = 0` and `outD = 0` across all 13 census cases).

**Results (clean 3-way builds, VM posing as 10/20 cores):**
- `text_rep100` / `rep200` (0 ms): 185.0 -> 126.2 MiB (−58.8 vs `#4250`, +19.7 vs `0.5.43`); 190.8 -> 125.8 MiB (−65.0, +18.5).
- `records_rep100` / `rep200` (0 ms): 255.2 -> 141.3 MiB (−113.9, +38.3, 0.1 MiB spread); 278.6 -> 141.9 MiB (−136.7, +48.4).
- `random_rep100` / `rep200` (0 ms): 241.4 -> 138.1 MiB (−103.3, +30.7); 261.5 -> 138.0 MiB (−123.5, +31.5).
- Distinct long members and slow consumers (`3 ms/MiB`) match the same flat plateaus.
- Short-corpus 4T gains vs `0.5.43` preserved in both Default (D) and JCC32 (J) layouts (`text` 0.839 / 0.821, `pattern` 0.377 / 0.306, `pattern-gen` 0.289 / 0.325, `runs` 0.897 / 0.849, `onebyte` 0.791 / 0.826, `joined600` 0.461 / 0.416).
- All unit tests, `reader_panic`, `service_default`, `cpu_identity`, `parity-check` (1–20W, malformed, source I/O errors, panic, early drop), `shapes_differential.py` (seed 78: 250 inputs, 190 damaged, 7 readers, 1316 readings with errors, 0 differences), `cargo fmt --check`, and `cargo clippy --lib --tests -- -D warnings` pass.

**What's next:** Independent review of the successor PR against `4442650c` and coordination with `#4250` before deciding whether to fold into `#4250` or run `bench-sparse-open-long-i9` on the successor. **Not queued for i9** — waits on review and Louis's reserved owner decision on `#4250`.

**Caveats:** 10T/20T memory runs are on a 4-CPU VM posing as 10/20 cores (memory/ownership exact, wall times indicative). `0.5.43` trims 16–20T to 6 workers while `ComposedStream` runs all `W` threads (~9 MiB/worker linear scaling). Physical Wikidata corpus was not present on this VM.

**Incidents:** none
