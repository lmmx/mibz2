# Frozen Plan & Kill Rule: Reuse Output Memory (PR #3634 + Neon #9 Reclaimable Huge-Page Slab Pool)

- **Claim ID:** `decoder-composition--reuse-output-slab-pool`
- **Mechanism:** `reclaimable-hugepage-output-slab-pool`
- **Ranking Reference:** Rank 3 in `docs/journal/2026-12-17-moonshots/README.md`; Idea #9 in `docs/journal/2026-12-17-neon-moonshots.md` ("Process-Local Reclaimable Huge-Page Slab Pool").
- **Base Commit:** `origin/master` (`v0.5.33` tree). Zero edits to `src/`; all prototype code lives strictly inside `research/composition-probes/reuse-output-slab-pool/`.
- **Date Frozen:** 2026-12-17 (frozen BEFORE any timing).

## 1. Prior Attempts Cited & What Is New

1. **PR #3634 (`research/reuse-memory-between-decodes`, `decoder-composition--reuse-memory-between-decodes`):**
   Built `ParallelDecoder` + `OutputBuf` + `DecodeSliceError` in `src/` and measured 4 KiB caller-owned buffer reuse on `1× wikidata.bz2` (209.7 MB) and 128 small mixed files (30.7 MB) on the **default** build only. Found output-buffer reuse cut Wikidata repeat wall `-18.4%` (`O_caller_slice`, `604.6 -> 493.2 ms`) and combined decoder + output reuse cut `-20.3%` (`481.6 ms`, `-99.6%` minor faults), while small files dropped `-46.2%`.
2. **`2026-12-17-direct-route-wall-ledger`:**
   Priced fresh output provisioning at `18%` of call CPU (`204.8k` minor faults on Wikidata ×4), showed `MADV_HUGEPAGE` alone with ordinary writes cut faults 33× (`0.969×` wall on Qbase, `0.914×` including drop), and flagged reused/caller-owned output buffers as an open API question.
3. **`decoder-composition--output-write-allocate` (2026-12-07):**
   Scoped STOP for non-temporal stores under the pinned `Read` contract; noted prefaulted whole-output buffers avoid write-allocate/fault costs outside that contract.
4. **`parallel-decoder-pool-and-sysfs-cache` (`frontier/claims/parallel-decoder-pool-and-sysfs-cache.toml`):**
   `idea` claim awaiting owner API decision (`needs_louis`) for reusable parallel decoder + sysfs cache.

**What is new here:**
- Evaluates **Neon #9's process-local reclaimable 2 MiB huge-page slab pool** (`mmap` + `MADV_HUGEPAGE` + `MADV_FREE` on drop, returning contiguous `DecodedBuf: Deref<Target = [u8]>`) head-to-head against PR #3634's 4 KiB caller-owned buffer reuse (`OutputBuf` / `&mut [u8]`) and 2 MiB THP caller-owned buffers, all built strictly outside `src/` using `mibz2::placed::contiguous::try_decode_into`.
- Tests **both** default release builds and **32-byte branch-aligned** release builds (`RUSTFLAGS="-C llvm-args=-x86-branches-within-32B-boundaries"`).
- Tests **both** Wikidata (`1× wikidata.bz2`, 209.7 MB decoded, exact pinned SHA-256 `82f65ace0731962d...`) and a large **non-Wikidata** corpus (`text_x8`, 127.0 MB decoded, 8× the repo's deterministic `text` corpus).
- Measures **first decode** (cold process, including allocation/setup and initial faults) and **repeat decodes** (calls 1..4) **separately**, charging every cost including drop/reclaim.
- Directly verifies Linux `MADV_FREE` behavior (`/proc/self/smaps_rollup` `LazyFree` bytes and minor fault count across 10 back-to-back repeat decodes).
- Brings a unified proposed public API shape (`ParallelDecoder`, `OutputBuf`, `DecodedBuf`, `DecodeSliceError`, plus strict error-safety invariants) for owner decision before any `src/` merge.

## 2. Arms Tested (All at `t = 4`, No CPU-Name Gates)

1. `B0_baseline_par`: shipped `mibz2::decode_parallel(data, 4)` (fresh `Vec<u8>`, dropped each call).
2. `B1_fresh_direct`: shipped `mibz2::placed::contiguous::decode_whole(data, 4, 4)` (ungated fresh direct placement, 4 KiB `Vec<u8>`, dropped each call).
3. `O_slice_4k`: caller-owned reusable 4 KiB `Vec<u8>` buffer (`OutputBuf`-style, zero-`memset` on repeat, `try_decode_into` with error-safe fallback + dirty-prefix scrub).
4. `O_slice_thp`: caller-owned reusable 2 MiB `MADV_HUGEPAGE` `mmap` buffer (`try_decode_into`, zero-`memset` on repeat, error-safe scrub).
5. `P_slab_4k_madv_free`: process-local reclaimable 4 KiB slab pool (`mmap` + `MADV_FREE` on `DecodedBuf::drop`, zero-syscall reuse on next call, error-safe scrub before recycle).
6. `P_slab_thp_madv_free`: **Neon #9** — process-local reclaimable 2 MiB huge-page slab pool (`mmap` + `MADV_HUGEPAGE` + `MADV_FREE` on `DecodedBuf::drop`, returning contiguous `DecodedBuf`).
7. `P_slab_thp_warm`: process-local 2 MiB huge-page slab pool **without** `MADV_FREE` on drop (control isolating `MADV_FREE` syscall/re-fault overhead on Linux 6.18).

All arms are run in **fresh OS subprocesses** across **5 paired alternating rounds** (under `flock /tmp/mibz2-heavy.lock`), each subprocess executing 5 calls (`Call 0` = first decode incl. setup/alloc; `Calls 1..4` = repeat decodes, median reported), checking exact byte length and FNV-64 / SHA-256 against `mibz2::decode` on every call.

## 3. Frozen Kill Rule

The investigation is **KILLED (STOP)** if ANY of the following holds on the 4-vCPU VM (5 paired alternating fresh-process rounds at `t = 4`, all setup/alloc/drop costs charged):

- **K1 (Wikidata repeat floor):** Neither `P_slab_thp_madv_free` nor `O_slice_4k`/`O_slice_thp` achieves `>= 10%` repeat-decode wall reduction vs `B0_baseline_par` (`ratio <= 0.90`) AND `>= 5%` repeat-decode wall reduction vs `B1_fresh_direct` (`ratio <= 0.95`) on **both** default and 32-byte branch-aligned builds on `wikidata`.
- **K2 (Non-Wikidata generality):** On `text_x8` (127.0 MB), the best reuse arm fails to achieve `>= 5%` repeat-decode wall reduction vs `B0_baseline_par` (`ratio <= 0.95`) on **both** default and 32-byte branch-aligned builds, OR regresses repeat wall (`> 1.015×` vs `B1_fresh_direct`).
- **K3 (First-call tax bound):** On first decode (Call 0, including slab/buffer allocation and setup), `P_slab_thp_madv_free` regresses wall time by `> 10%` (`> 1.10×`) vs `B1_fresh_direct` on either `wikidata` or `text_x8` (either build).
- **K4 (Reclaimable `MADV_FREE` viability — scoped to the slab pool):** If `P_slab_thp_madv_free` fails to mark dropped pages `LazyFree` in `/proc/self/smaps_rollup`, OR incurs `> 5%` of fresh minor page faults during 10 back-to-back unpressured repeat decodes, OR is `> 2%` slower than `O_slice_4k` on repeat decodes, then the `MADV_FREE` slab pool specifically is KILLED (caller-owned `OutputBuf` / `&mut [u8]` reuse is scored independently against K1–K3).
- **K5 (Correctness & Error Safety):** Any byte mismatch, missed CRC error, malformed-input `Error` parity mismatch vs `mibz2::decode`, or any unverified byte exposed after an error or overflow (`BufferTooSmall`) immediately stops the candidate.

## 4. Clearance & i9 Gate

- Register an i9 run **ONLY** if K1, K2, K3, and K5 all clear on both default and 32-byte branch-aligned builds.
- Queue any registered i9 run behind existing i9 work; no `src/` merges and no CPU-name gates.
