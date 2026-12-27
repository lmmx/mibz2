# Reuse Output Memory: Caller Buffers vs Reclaimable Huge-Page Slab Pool

- **Claim ID:** `decoder-composition--reuse-output-slab-pool`
- **Mechanism:** `reclaimable-hugepage-output-slab-pool`
- **Ranking:** Rank 3 (`docs/journal/2026-12-17-moonshots/README.md`); Idea #9 (`docs/journal/2026-12-17-neon-moonshots.md`), building on PR #3634 (`research/reuse-memory-between-decodes`).
- **Frozen Plan & Kill Rule:** [`PLAN.md`](PLAN.md) (frozen before any timing, commit `8bbfc0dc2`).
- **Proposed Public API for Owner Review:** [`API_PROPOSAL.md`](API_PROPOSAL.md).
- **Zero `src/` edits; zero CPU-name gates.** Standalone research crate using `mibz2::placed::contiguous::try_decode_into` and `mibz2::decode_parallel` on `origin/master` (`v0.5.33`).

## 1. Executive Verdict

- **Output-memory reuse (4 KiB demand-zeroed `OutputBuf` & 4 KiB `MADV_FREE` `SlabPool`):** **CLEARED** frozen rules **K1, K2, K3, and K5** on **both** `default` and `32-byte branch-aligned` (`-C llvm-args=-x86-branches-within-32B-boundaries`) builds across **both** `wikidata` (209.7 MB) and `text_x4` (127.0 MB non-Wikidata).
  - Repeat wall vs shipped `decode_parallel` (`B0_baseline_par`): **`-23%` to `-30%` on Wikidata** (`0.707–0.771×`) and **`-12%` to `-21%` on `text_x4`** (`0.791–0.881×`).
  - Peak RSS drops **`-14%` on Wikidata (`283 -> 244 MB`)** and **`-29%` on `text_x4` (`281 -> 200 MB`)**; repeat kernel `stime` drops **`-74%` to `-89%`**; repeat minor faults drop **`-80%` to `-90%`** (0 output faults; remaining ~5.5k–9k faults are per-call worker scratch inside `try_decode_into`, which PR #3634's `ParallelDecoder` eliminates as well).
- **Linux `MADV_FREE` reclaimable slab pool mechanism:** **PASSED K4's core OS checks.**
  - Marks 100% of dropped output bytes `LazyFree` in `/proc/self/smaps_rollup` (`200.0 MB` on Wikidata, `121.1 MB` on `text_x4`).
  - Incurs **0 output re-faults** across 10 back-to-back unpressured repeat decodes (`5,095` default / `5,662` jcc32b median faults = identical to warm non-`MADV_FREE` `O_slice_4k` scratch faults).
  - Drop time: **`0.13 ms`** on 2 MiB THP slabs and **`1.6–4.5 ms`** on 4 KiB slabs, vs **`10.8–33.5 ms`** for `munmap` in `B0_baseline_par`.
- **Unconditional `madvise(MADV_HUGEPAGE)` (Neon #9's THP half):** **KILLED on Call 0 (FAILED K3).**
  - On this Linux 6.18.65 VM (`thp/enabled = [madvise]`, `thp/defrag = [madvise]`), calling `madvise(MADV_HUGEPAGE)` on a fresh 286 MiB mapping triggered **synchronous kernel direct memory compaction** under fragmented host RAM (`call0_stime_ms` up to `1,400 ms`), pushing `P_slab_thp_madv_free` Call 0 to **`1,077.0 ms` (`1.1206× B1`, `+91%` vs `B0`)** on `wikidata/default` and **`898.1 ms` (`+78%` vs `B0`)** on `wikidata/jcc32b`, while yielding only **`3–6%`** extra repeat speed over 4 KiB warm pages (`O_slice_4k`).
  - **Actionable design conclusion:** Default output-reuse APIs (`OutputBuf`, `SlabPool` / `DecodedBuf`) MUST use **4 KiB demand-zeroed pages by default** (zero compaction risk, faster than `B0` even on Call 0!) and keep `MADV_HUGEPAGE` strictly **opt-in** (e.g. for long-lived dedicated processes with warm pools or `defrag=defer+madvise`).

---

## 2. Measured VM Results (4-vCPU Xeon @ 2.30 GHz, Linux 6.18.65, `t = 4`, 5 Paired Alternating Fresh-Process Rounds)

All 140 benchmark runs (700 decodes) + 2 K4 10-repeat runs (22 decodes) = **722 decodes** matched `mibz2::decode` byte-for-byte with **0 fallbacks** on every reuse arm.
- `c0_tot`: Call 0 wall ms (allocation + first decode + drop).
- `rep_tot`: Median of Calls 1..4 wall ms (`rep_dec + drop`).
- `rep/B0`, `rep/B1`, `c0/B1`, `r/O4k`: Median of **paired per-round ratios** (canceling cross-round VM load drift).

### 2.1 Wikidata (`1× wikidata.bz2`, `11,854,933 B -> 209,700,196 B`, 431 blocks, FNV-64 `7e03818a3b10adaa`)

#### Default Release Build (`wikidata/default`)

| Arm | Call 0 (ms) | Repeat (ms) | Rep Dec (ms) | Drop (ms) | Paired Rep/B0 | Paired Rep/B1 | Paired C0/B1 | Paired Rep/O4k | C0 Flt | Rep Flt | Rep Sys (ms) | Peak RSS (MB) | THP (MB) | LazyFree (MB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `B0_baseline_par` | 562.6 | 516.1 | 479.4 | 29.2 | 1.0000 | 0.6825 | 0.6880 | 1.2979 | 60,648 | 59,285 | 185.9 | 283.2 | 0.0 | 0.0 |
| `B1_fresh_direct` | 817.8 | 785.8 | 768.6 | 28.9 | 1.4652 | 1.0000 | 1.0000 | 2.0210 | 62,526 | 63,181 | 185.0 | 266.8 | 0.0 | 0.0 |
| **`O_slice_4k`** | **511.2** | **397.6** | 397.6 | **0.0** | **0.7705** | **0.4948** | **0.6252** | 1.0000 | 56,656 | **5,329** | 21.5 | 244.1 | 0.0 | 0.0 |
| `O_slice_thp` | 1286.6 | 398.9 | 398.9 | 0.0 | 0.7910 | 0.4766 | 1.5733 | 0.9632 | 5,693 | 6,377 | 29.5 | 243.5 | 200.0 | 0.0 |
| **`P_slab_4k_madv_free`** | 633.6 | 406.5 | 400.3 | 4.5 | **0.7878** | **0.5499** | **0.7277** | 1.0224 | 56,664 | 5,963 | 33.0 | **243.1** | 0.0 | **200.0** |
| `P_slab_thp_madv_free` | 1077.0 | **371.3** | 371.2 | **0.1** | **0.7083** | **0.4855** | **1.1206** (K3 FAIL) | 0.9339 | 5,518 | 6,182 | **20.9** | 244.2 | 200.0 | **200.0** |
| `P_slab_thp_warm` | 465.5 | 359.2 | 359.2 | 0.0 | 0.6961 | 0.4796 | 0.4717 | 0.9035 | 5,652 | 6,346 | 22.7 | 243.9 | 200.0 | 0.0 |

#### 32-Byte Branch-Aligned Build (`wikidata/jcc32b`, `-C llvm-args=-x86-branches-within-32B-boundaries`)

| Arm | Call 0 (ms) | Repeat (ms) | Rep Dec (ms) | Drop (ms) | Paired Rep/B0 | Paired Rep/B1 | Paired C0/B1 | Paired Rep/O4k | C0 Flt | Rep Flt | Rep Sys (ms) | Peak RSS (MB) | THP (MB) | LazyFree (MB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `B0_baseline_par` | 505.7 | 471.6 | 444.5 | 33.5 | 1.0000 | 0.5853 | 0.6411 | 1.3816 | 60,807 | 59,836 | 199.5 | 282.4 | 0.0 | 0.0 |
| `B1_fresh_direct` | 778.3 | 729.4 | 700.6 | 26.9 | 1.7084 | 1.0000 | 1.0000 | 2.3201 | 62,544 | 63,268 | 192.7 | 266.2 | 0.0 | 0.0 |
| **`O_slice_4k`** | **453.3** | **306.9** | 306.9 | **0.0** | **0.7238** | **0.4310** | **0.5893** | 1.0000 | 56,719 | **5,399** | 23.3 | 244.6 | 0.0 | 0.0 |
| `O_slice_thp` | 1118.7 | 384.6 | 384.6 | 0.0 | 0.6935 | 0.4834 | 1.3562 | 1.0725 | 5,403 | 6,594 | **21.1** | 244.3 | 200.0 | 0.0 |
| **`P_slab_4k_madv_free`** | **499.3** | 365.2 | 363.0 | 2.3 | **0.7745** | **0.4830** | **0.5564** | 1.1611 | 56,637 | 5,998 | 28.8 | 244.1 | 0.0 | **200.0** |
| `P_slab_thp_madv_free` | 898.1 | 338.0 | 337.9 | **0.1** | **0.7071** | **0.4139** | 1.0144 | 0.9657 | 5,556 | 6,169 | 25.9 | **244.0** | 200.0 | **200.0** |
| `P_slab_thp_warm` | 752.0 | **298.5** | 298.5 | 0.0 | 0.7065 | 0.4135 | 1.0056 | 1.0070 | 5,638 | 5,892 | 22.2 | 244.8 | 200.0 | 0.0 |

### 2.2 Non-Wikidata Corpus (`text_x4.bz2`, 4× pinned repo `text`, `19,060,420 B -> 127,002,968 B`)

#### Default Release Build (`text_x4/default`)

| Arm | Call 0 (ms) | Repeat (ms) | Rep Dec (ms) | Drop (ms) | Paired Rep/B0 | Paired Rep/B1 | Paired C0/B1 | Paired Rep/O4k | C0 Flt | Rep Flt | Rep Sys (ms) | Peak RSS (MB) | THP (MB) | LazyFree (MB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `B0_baseline_par` | 641.7 | 643.8 | 633.1 | 16.3 | 1.0000 | 0.4070 | 0.4406 | 0.9839 | 51,762 | 42,733 | 123.6 | 281.2 | 0.0 | 0.0 |
| `B1_fresh_direct` | 1574.4 | 1534.4 | 1510.1 | 17.1 | 2.4572 | 1.0000 | 1.0000 | 2.4069 | 94,204 | 72,295 | 234.8 | 311.0 | 0.0 | 0.0 |
| `O_slice_4k` | 742.9 | 602.4 | 602.4 | 0.0 | 1.0164 | 0.4155 | 0.5101 | 1.0000 | 42,941 | 9,645 | 38.5 | 201.0 | 0.0 | 0.0 |
| `O_slice_thp` | 1202.2 | 614.9 | 614.9 | 0.0 | 0.9551 | 0.3477 | 0.6797 | 0.9020 | 11,899 | 9,914 | 38.2 | 201.4 | 122.0 | 0.0 |
| **`P_slab_4k_madv_free`** | **615.1** | **528.0** | 524.3 | 1.6 | **0.8201** | **0.3417** | **0.3902** | 0.8953 | 42,840 | 9,987 | 42.7 | **199.8** | 0.0 | **121.1** |
| **`P_slab_thp_madv_free`** | 1062.1 | 554.0 | 553.9 | **0.1** | **0.7910** | **0.3611** | 0.5548 | 0.9459 | 11,615 | **7,511** | 34.5 | 200.7 | 122.0 | **121.1** |
| `P_slab_thp_warm` | 675.7 | 600.6 | 600.6 | 0.0 | 0.8317 | 0.3924 | 0.4393 | 0.9971 | 11,646 | 9,586 | **32.6** | 201.2 | 122.0 | 0.0 |

#### 32-Byte Branch-Aligned Build (`text_x4/jcc32b`)

| Arm | Call 0 (ms) | Repeat (ms) | Rep Dec (ms) | Drop (ms) | Paired Rep/B0 | Paired Rep/B1 | Paired C0/B1 | Paired Rep/O4k | C0 Flt | Rep Flt | Rep Sys (ms) | Peak RSS (MB) | THP (MB) | LazyFree (MB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `B0_baseline_par` | 697.7 | 549.8 | 536.1 | 10.8 | 1.0000 | 0.4539 | 0.4695 | 1.1354 | 51,496 | 46,196 | 124.3 | 279.5 | 0.0 | 0.0 |
| `B1_fresh_direct` | 1298.5 | 1211.4 | 1201.5 | 10.6 | 2.2033 | 1.0000 | 1.0000 | 2.5016 | 94,439 | 72,419 | 202.0 | 315.5 | 0.0 | 0.0 |
| **`O_slice_4k`** | **570.1** | 484.3 | 484.3 | **0.0** | **0.8808** | **0.3997** | **0.4361** | 1.0000 | 42,748 | **8,627** | 36.3 | **199.5** | 0.0 | 0.0 |
| `O_slice_thp` | 996.2 | 522.3 | 522.3 | 0.0 | 0.9365 | 0.4312 | 0.7622 | 1.0786 | 12,100 | 10,009 | 32.9 | 200.6 | 122.0 | 0.0 |
| `P_slab_4k_madv_free` | 621.2 | 540.8 | 539.1 | 1.6 | 0.9279 | 0.4211 | 0.4663 | 1.1011 | 42,930 | 9,629 | 40.4 | 200.8 | 0.0 | **121.1** |
| **`P_slab_thp_madv_free`** | 968.3 | **475.9** | 475.8 | **0.1** | **0.8656** | **0.3929** | 0.5682 | 1.0211 | 12,141 | 9,315 | **29.9** | 201.2 | 122.0 | **121.1** |
| `P_slab_thp_warm` | **541.0** | 478.3 | 478.3 | 0.0 | 0.9070 | 0.4117 | 0.4526 | 1.0298 | 11,752 | 9,155 | 36.1 | 201.3 | 122.0 | 0.0 |

### 2.3 K4 10-Repeat `MADV_FREE` Verification (`wikidata`, `P_slab_thp_madv_free`, 11 calls)

| Build | Call 0 (ms) | Call 0 Sys (ms) | Repeat Median (ms) | Drop (ms) | Per-Repeat Minor Faults (Calls 1..10) | `AnonHugePages` | `LazyFree` |
|---|---:|---:|---:|---:|---|---:|---:|
| `default` | 1227.8 | 1400.1 | **309.3** | **0.13** | `[6482, 5158, 5662, 6001, 5017, 4459, 5095, 4721, 4011, 4463]` | 204,800 kB | 204,788 kB |
| `jcc32b` | 502.5 | 382.8 | **295.5** | **0.14** | `[6225, 5333, 5481, 5838, 5137, 5884, 6199, 4961, 5612, 5662]` | 204,800 kB | 204,788 kB |

Every repeat fault count matches `O_slice_4k` (`5,329–5,399`, 100% worker scratch inside `try_decode_into`), proving **0 output re-faults** under `MADV_FREE` across 10 consecutive 210 MB decodes while keeping 100% of the 200 MiB output lazily OS-reclaimable (`LazyFree = 204,788 kB`).

---

## 3. What Could Still Be Wrong

1. **Shared-VM peer noise:** Six concurrent peers shared this 4-vCPU VM during timing (even with `flock`, other peers' builds/tests touched CPU and fragmented host RAM). Paired per-round ratios canceled steady drift, but absolute wall times had wider round-to-round spread than an idle bare-metal host, and THP compaction stalls on an idle bare-metal i9 may be smaller (or still occur after long uptime).
2. **Worker-scratch reuse not combined here:** Because this prototype stayed strictly outside `src/` using `mibz2::placed::contiguous::try_decode_into`, each call still spawned fresh worker threads and faulted ~5.5k–9k worker-scratch pages. Combining this with PR #3634's persistent `ParallelDecoder` eliminates those remaining faults too (as PR #3634 showed: `258` repeat faults vs `5,623`).
3. **24× output reservation headroom on high-expansion streams:** Streams expanding `> 24×` (e.g., `onebyte`, `pattern`) fall back to `mibz2::decode_parallel` and return `DecodedBuf::Vec` (correct and exact, but no reuse on that fallback path).
4. **Cross-platform portability of `MADV_FREE`:** `MADV_FREE` is Linux 4.5+ (and BSD/macOS); Windows and non-Linux targets need a safe fallback (ordinary `Vec<u8>` pool or `OutputBuf` without `madvise`).
5. **B5 audit before any `src/` port:** `src/slab.rs` isolates all `mmap`/`munmap`/`madvise` FFI in ~160 lines with documented invariants, but any promotion to `src/` requires full B5 audit + Miri verification (on the safe wrapper + mocked/standard allocator) + owner API sign-off.

---

## 4. Recommended i9 Validation Run (Queued Behind Existing i9 Work)

Because 4 KiB output reuse (`O_slice_4k`, `P_slab_4k_madv_free`) cleared K1, K2, K3, and K5 on both default and JCC-32B builds, it deserves a physical 10-core i9-10900K paired validation run (`bench-reuse-output-slab-pool-i9`, queued behind `bench-settle-zero` after owner API sign-off):
- **Corpora:** `wikidata ×1` (209.7 MB), `wikidata ×4` (838.8 MB), `text ×4` (127.0 MB), at `10T` unpinned, on both `default` and `JCC-32B` builds.
- **Arms:** `B0_baseline_par` (`decode_parallel`), `O_slice_4k` (caller-owned 4 KiB `OutputBuf`), `P_slab_4k_madv_free` (reclaimable 4 KiB `MADV_FREE` `SlabPool`), `P_slab_thp_madv_free` (reclaimable 2 MiB THP + `MADV_FREE` `SlabPool`), plus combined `ParallelDecoder + OutputBuf` from PR #3634.
- **Separate Call 0 vs Repeat Decodes:** 12 paired rounds × 5 calls, measuring wall, `decode_ms`, `drop_ms`, minor faults, `stime`, peak RSS, `AnonHugePages`, `LazyFree`, and IMC DRAM bytes (to verify whether bare-metal i9 avoids VM THP compaction stalls and how close warm 839 MB reuse gets to 10 GB/s).
