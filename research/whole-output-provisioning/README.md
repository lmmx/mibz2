# Whole-Output Provisioning: Huge Pages, Parallel Pre-Faulting, and Reusable Output Buffers

- **Claim:** `whole-output-provisioning`
- **Frozen protocol (pre-data, C1a/C2):** [`PROTOCOL.md`](PROTOCOL.md) (committed at `6bb017388cad0cecc93b350142fc31818805f292`)
- **Baseline pin:** `19dc3bc561695b0b277dd36375bcac97c47a300a` (`origin/master`, v0.5.33 + Qbase deferred interval tour + fixed-capacity direct contiguous placement `src/placed/contiguous/budget.rs`)
- **Candidate harness pin:** `1f2f51c8a3055626c91875cf3338474e0a86cfe6`
- **Registered cooperative i9 comparison:** [`bench/cooperative/bench-direct-prefault-i9.json`](../../bench/cooperative/bench-direct-prefault-i9.json) (Arm b winner: `direct-worker-mpw` vs `direct-plain`, zero `src/` edits, no duplication of PR #3478/#3703's `bench-direct-output-hugetlb-i9`)
- **Path coordination:** Production `src/` is untouched on this branch; no overlap with `contiguous-large-output` (PR #3628 on `src/placed/contiguous/budget.rs` and `src/demand_zero.rs`) or `decoder-composition--whole-output-page-provisioning` (PR #3478/#3703 on `bench-direct-output-hugetlb-i9`).

## Executive Summary Across All Three Arms

All three arms requested by `whole-output-provisioning` were implemented on the shipped 0.5.33 fixed-capacity direct contiguous route (`try_zeroed(shape.capacity)` + `Decode::epoch` + `truncate` + `shrink_to_fit`), verified 100% byte-exact against sequential `mibz2::decode` and `libbzip2` with full malformed-input parity across `wikidata-x4` (838,800,784 B), `text-x8` (63,501,400 B), `text-x4` (31,750,700 B), and `random` (2,000,000 B), audited under `strace` and `RLIMIT_AS`, and benchmarked in fresh-subprocess interleaved rounds across both `default` and 32-byte branch-aligned (`JCC-32B`) builds on a 4-vCPU Xeon KVM (`Linux 6.18.65`, 16 GiB RAM, `thp/enabled=[madvise]`, `thp/defrag=[madvise]`, `HugePages_Total=0`, rustc 1.99.1).

| Arm | Mechanism | Verdict (VM screen; bare-metal i9 status) | Headline VM Finding (`default` / `JCC-32B`, `wikidata-x4` 838.8 MB) |
|---|---|---|---|
| **Arm (a)** | `A1_hugetlb` (`GLIBC_TUNABLES=glibc.malloc.hugetlb=1`) | **Coordinated with #3478 / #3703** (`bench-direct-output-hugetlb-i9`, not duplicated) | `-96.4%` faults, `drop_s 77.7 -> 2.9 ms`, `844 MiB` `AnonHugePages`, but `1.81x / 2.96x` API regression on VM from `thp/defrag=[madvise]` compaction (`sys_s 403 -> 5,459-6,004 ms`). Bare-metal 128 GB i9 verdict belongs to #3703. |
| **Arm (a)** | `A2_madv_hp` (`madvise(MADV_HUGEPAGE)` inside `src/`) | **STOP** (scoped `dead-ends.tsv`) | `0` `mremap` `EFAULT` on fixed-capacity `shrink_to_fit` (`strace`), but `1.95x / 1.63x` API regression on `wikidata-x4`, `1.11x / 1.20x` on `text-x4`, and compaction-stall hazard (corroborates #3621/#3623/#3653/#3655). |
| **Arm (a)** | Explicit `mmap(MAP_HUGETLB)` | **NOT-DEFAULT** | `probe_map_hugetlb(2 MiB)` returns `ENOMEM (errno=12)` because `HugePages_Free == 0` on default Linux hosts without admin `vm.nr_hugepages`. |
| **Arm (b)** | **`B1_worker_mpw_16m`** (worker-side 4 KiB `MADV_POPULATE_WRITE` inside `Work::Finish`, gated `shape.capacity >= 16 MiB`) | **CLEARED -> i9 registered** (`bench-direct-prefault-i9`) | **27/28 wins** across all 4 `wikidata-x4` cells (7-round confirmation): **`W4` `0.9553 [0.9214,0.9904]` / `0.8931 [0.8225,0.9698]`**, **`W2` `0.9170 [0.8903,0.9446]` / `0.9362 [0.9063,0.9671]`**; total CPU **`0.918-0.945x`**; `sys_s` **`-19% to -33%`**; `+0.0 MiB` peak RSS; 4/4 `RLIMIT_AS` PASS; `0` `mremap` `EFAULT`; `0` extra threads; neutral on `text-x8` and `random`. |
| **Arm (b)** | `B2_async_mpw` / `B3_async_touch` (2 bounded-horizon helper threads) | **STOP** (scoped `dead-ends.tsv`) | Both lose on `wikidata-x4` (`1.013-1.227x` at `W=4`, `1.031-1.087x` at `W=2` JCC-32B), inflate `sys_s` (`+13-66%`), add `+166-170 MiB` `VmPeak` from glibc per-thread arenas/stacks, and `B2_async_mpw` **aborts** (`rc=-6`) under `384 MiB` `RLIMIT_AS` on `text-x8`. |
| **Arm (b)** | `B4_sync_par_mpw` (upfront parallel `MADV_POPULATE_WRITE` over full `shape.capacity`) | **STOP** (scoped `dead-ends.tsv`) | Over-faults `+30k` unused budget pages (`+117.6 MiB` peak RSS: `871 -> 989 MiB`) and regresses `wikidata-x4` (`1.138x / 1.190x` at `W=4`, `1.102x` at `jcc32/W2`, `0/5` wins). |
| **Arm (c)** | **`C1_reuse_buf`** (`OutputBuf` zero-`memset` reusable buffer) vs `C2_reuse_vec_clear` | **CLEARED -> API shape in `needs_louis`** (RULES D) | On 838.8 MB `wikidata-x4` repeat: **`0.7131 [0.5468,0.9300]` (5/5)** default / **`0.8516` (`926.7 vs 1200.1 ms`, -22.8% med)** JCC-32B; `sys_s -85% to -88%` (`403 -> 61 ms` / `365 -> 43 ms`); `minflt -97%` (`211k -> 6.5-7.0k`); `drop_s 78 -> 0 ms`; also `-10% to -13%` on `text-x4` and `random`. Plain `&mut Vec<u8>` (`C2_reuse_vec_clear`) adds `+117 MiB` RSS and `+196 ms` on JCC-32B repeat. |

---

## Part 1: Verification, `strace` (`mremap` `EFAULT`), `MAP_HUGETLB`, and `RLIMIT_AS`

Reproducible driver: `python3 research/whole-output-provisioning/run_screen.py` (raw outputs in `data/vm_screen_summary.json` and `data/vm_screen_raw.jsonl`).

### Exactness, Malformed Parity, and `MAP_HUGETLB`
- Both `default` and `JCC-32B` binaries passed `--verify` across `random.bz2` (2,000,000 B, hash `e33f70348271d46e`), `text-x4.bz2` (31,750,700 B, hash `726d3c5adc3d42f0`), and `wikidata.bz2` (209,700,196 B, hash `59f7476f7df7e002`), plus hash parity on every timed `wikidata-x4` (838,800,784 B) and `text-x8` (63,501,400 B) run.
- Truncated and mid-stream bit-flipped inputs returned `None` across every arm, and `C1_reuse_buf` / `C2_reuse_vec_clear` exposed empty output (`as_slice().is_empty()`) after every error.
- `probe_map_hugetlb(2 MiB)` returned `ok=false, errno=12 (ENOMEM)` with `/proc/meminfo` `HugePages_Total: 0`, `HugePages_Free: 0`. Explicit `MAP_HUGETLB` cannot be a default path on standard Linux hosts.

### `#3466` `mremap` `EFAULT` Audit (`strace -f -qq -e trace=mremap,madvise` on `wikidata-x4`)

| Arm | `rc` | `mremap` OK | `mremap` `EFAULT` | `MADV_HUGEPAGE` OK | `MADV_POPULATE_WRITE` OK | `MADV_POPULATE_WRITE` err |
|---|--:|--:|--:|--:|--:|--:|
| `B0_direct` | 0 | 48 | **0** | 0 | 0 | 0 |
| `A1_hugetlb` | 0 | 44 | **0** | 5 | 0 | 0 |
| `A2_madv_hp` | 0 | 56 | **0** | 1 | 0 | 0 |
| `B1_worker_mpw` | 0 | 41 | **0** | 0 | 674* | **0** |
| `B2_async_mpw` | 0 | 43 | **0** | 0 | 107 | **0** |

*\*`strace -f` records concurrent overlapping thread calls as `<unfinished>/<resumed>`; 674 completed non-interleaved lines matched the single-line regex and all remaining ~1,050 resumed with `= 0` (`madv_populate_write_err = 0`).*

**Root-cause confirmation for `#3466`:** As established in PR #3478 Part 1 (`research/composition-probes/whole-output-page-provisioning/README.md`), `#3466`'s `mremap` `EFAULT` (4.46× slowdown, +647 MiB RSS) occurs specifically when interior `madvise(MADV_HUGEPAGE)` splits a single `mmap` VMA and glibc later attempts `mremap(..., MREMAP_MAYMOVE)` to **grow** that VMA. On the shipped 0.5.31+ direct contiguous route (`src/placed/contiguous/budget.rs`), `try_zeroed(shape.capacity)` allocates once and only calls `shrink_to_fit()` (which unmaps the tail without growing), producing **0 `mremap` `EFAULT`** even under `A2_madv_hp` and `B1_worker_mpw`. Furthermore, `MADV_POPULATE_WRITE` does not change `vm_flags` or split the VMA at all.

### Constrained-Allocation (`RLIMIT_AS`) Suite

| Corpus (`RLIMIT_AS`) | `B0_direct` | `A1_hugetlb` | `A2_madv_hp` | `B1_worker_mpw` | `B2_async_mpw` | `B3_async_touch` | `B4_sync_par_mpw` | `C1_reuse_buf` |
|---|---|---|---|---|---|---|---|---|
| `random` (256 MiB) | PASS (203.7) | PASS (223.8) | PASS (207.9) | PASS (203.7) | PASS (226.3) | PASS (226.3) | PASS (181.7) | PASS (222.3) |
| `text` (256 MiB) | PASS (240.5) | PASS (242.6) | PASS (242.0) | PASS (244.0) | PASS (249.5) | PASS (250.2) | PASS (241.6) | PASS (241.0) |
| `text-x8` (384 MiB) | PASS (319.0) | PASS (328.4) | PASS (315.3) | PASS (323.2) | **FAIL (`rc=-6`)** | PASS (383.8) | PASS (322.1) | PASS (323.9) |
| `wikidata-x1` (680 MiB) | PASS (476.3) | PASS (476.6) | PASS (476.1) | PASS (476.2) | PASS (649.1) | PASS (640.1) | PASS (475.4) | PASS (476.1) |

Spawning 2 extra helper threads (`B2_async_mpw`, `B3_async_touch`) adds `+144` to `+173 MiB` of virtual address space (`VmPeak`: `476 -> 649 MiB` on `wikidata-x1`) from glibc per-thread malloc arenas and stacks, causing `B2_async_mpw` to abort at `384 MiB` on `text-x8`. `B1_worker_mpw` spawns **zero extra threads** and matches `B0_direct`'s `VmPeak` within `4 MiB` across all four limits.

---

## Part 2: Dual-Build All-Arms VM Screen (5 Shuffled Interleaved Rounds)

Full raw rows: `data/vm_screen_raw.jsonl`; summary: `data/vm_screen_summary.json`.

### Primary Workload: `wikidata-x4` (838,800,784 B), `W = 4` (Saturated Cores)

| Build | Arm | API ms | Wall ms | Drop ms | User ms | Sys ms | Minflt | HWM MiB | Peak MiB | AHP MiB | API vs `B0_direct` [95% CI] (wins) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `default` | `B0_direct` | 1406.44 | 1614.05 | 77.7 | 2799.2 | 402.7 | 211,110 | 871.1 | 1200.9 | 0.0 | `1.0000` |
| `default` | `B0_fallback` | 1414.12 | 1718.92 | 76.8 | 2670.5 | 648.3 | 218,555 | 880.5 | 2083.3 | 0.0 | `0.9541 [0.8746, 1.0408]` (3/5) |
| `default` | `A1_hugetlb` | 2676.81 | 2884.22 | 2.9 | 2568.2 | 5458.9 | 7,551 | 875.2 | 1202.8 | 844.0 | `1.8125 [1.3202, 2.4885]` (0/5) |
| `default` | `A2_madv_hp` | 2481.41 | 2663.33 | 3.0 | 2511.3 | 5314.6 | 7,490 | 872.8 | 1200.5 | 798.0 | `1.9543 [1.3875, 2.7526]` (0/5) |
| `default` | **`B1_worker_mpw`** | **979.18** | **1198.98** | 78.7 | 2720.7 | **305.2** | 211,000 | **870.6** | 1200.5 | 0.0 | **`0.7763 [0.6112, 0.9861]` (5/5)** |
| `default` | `B2_async_mpw` | 1510.87 | 1708.88 | 79.5 | 2590.0 | 545.8 | 211,164 | 871.3 | 1367.8 | 0.0 | `1.0132 [0.9094, 1.1290]` (2/5) |
| `default` | `B3_async_touch` | 1731.29 | 1918.75 | 76.2 | 2794.4 | 557.2 | 211,175 | 871.4 | 1366.6 | 0.0 | `1.1613 [0.9085, 1.4844]` (2/5) |
| `default` | `B4_sync_par_mpw` | 1440.68 | 1628.01 | 85.5 | 2366.5 | 505.5 | 241,187 | 988.7 | 1200.5 | 0.0 | `1.1378 [0.8280, 1.5636]` (2/5) |
| `default` | `C1_reuse_buf:call0` | 1484.86 | 1669.31 | 0.0 | 2772.1 | 440.3 | 211,067 | 870.9 | 1201.0 | 0.0 | `0.9336 [0.7719, 1.1293]` (4/5) |
| `default` | **`C1_reuse_buf:repeat`** | **1014.11** | **1204.31** | **0.0** | **2376.8** | **61.1** | **6,478** | 880.7 | 1201.0 | 0.0 | **`0.7131 [0.5468, 0.9300]` (5/5)** |
| `default` | `C2_reuse_vec_clear:call0` | 1831.53 | 2021.67 | 0.0 | 2602.2 | 635.6 | 241,165 | 988.7 | 1200.8 | 0.0 | `1.3891 [0.9544, 2.0216]` (0/5) |
| `default` | `C2_reuse_vec_clear:repeat` | 1041.68 | 1226.88 | 0.0 | 2571.5 | 51.8 | 6,482 | 998.8 | 1200.8 | 0.0 | `0.7673 [0.5737, 1.0261]` (5/5) |
| `jcc32` | `B0_direct` | 1200.14 | 1401.66 | 72.5 | 2631.7 | 365.3 | 211,133 | 871.2 | 1201.4 | 0.0 | `1.0000` |
| `jcc32` | `B0_fallback` | 1422.20 | 1637.17 | 78.9 | 2553.3 | 719.1 | 218,532 | 881.3 | 2080.6 | 0.0 | `1.1478 [1.0303, 1.2787]` (0/5) |
| `jcc32` | `A1_hugetlb` | 3283.64 | 3472.83 | 3.3 | 2411.0 | 6004.1 | 7,590 | 874.1 | 1202.3 | 842.0 | `2.9568 [2.3105, 3.7841]` (0/5) |
| `jcc32` | `A2_madv_hp` | 1954.33 | 2243.23 | 2.9 | 2450.3 | 1837.7 | 7,510 | 873.1 | 1200.9 | 798.0 | `1.6252 [1.0745, 2.4581]` (1/5) |
| `jcc32` | `B1_worker_mpw` | 1164.09 | 1358.08 | 75.6 | 2631.7 | **303.1** | 211,111 | **871.2** | 1201.5 | 0.0 | `1.0851 [0.7710, 1.5272]` (3/5)* |
| `jcc32` | `B2_async_mpw` | 1370.57 | 1559.17 | 73.8 | 2506.9 | 521.8 | 211,169 | 871.3 | 1368.0 | 0.0 | `1.2266 [0.8605, 1.7484]` (0/5) |
| `jcc32` | `B3_async_touch` | 1348.47 | 1534.86 | 75.5 | 2550.5 | 607.3 | 211,158 | 871.5 | 1367.3 | 0.0 | `1.2140 [0.8772, 1.6801]` (2/5) |
| `jcc32` | `B4_sync_par_mpw` | 1411.37 | 1595.49 | 78.0 | 2302.5 | 481.6 | 241,133 | 988.5 | 1200.4 | 0.0 | `1.1901 [1.0371, 1.3655]` (0/5) |
| `jcc32` | `C1_reuse_buf:call0` | 1323.30 | 1520.48 | 0.0 | 2629.0 | 378.1 | 211,111 | 871.0 | 1200.7 | 0.0 | `1.1872 [0.8435, 1.6708]` (2/5) |
| `jcc32` | **`C1_reuse_buf:repeat`** | **926.74** | **1131.92** | **0.0** | **2294.6** | **43.3** | **6,960** | 882.1 | 1200.7 | 0.0 | **`0.8516 [0.6779, 1.0699]` (4/5)** |
| `jcc32` | `C2_reuse_vec_clear:call0` | 1829.43 | 2023.04 | 0.0 | 2569.9 | 625.3 | 241,300 | 989.2 | 1201.5 | 0.0 | `1.9130 [1.1636, 3.1449]` (0/5) |
| `jcc32` | `C2_reuse_vec_clear:repeat` | 1122.68 | 1333.00 | 0.0 | 2462.2 | 46.3 | 7,164 | 998.9 | 1201.5 | 0.0 | `1.0909 [0.7271, 1.6367]` (2/5) |

*\*Two of five `jcc32/W4` rounds saw concurrent VM CPU contention; see Part 3's clean 7-round confirmation below (`0.8931 [0.8225, 0.9698]`, 7/7 wins).*

### Idle-Core Overlap Regime: `wikidata-x4`, `W = 2` (+ 2 Idle CPUs for `B2`/`B3`)

| Build | Arm | API ms | Wall ms | User ms | Sys ms | Minflt | HWM MiB | Peak MiB | API vs `B0_direct` [95% CI] (wins) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| `default` | `B0_direct` | 1535.91 | 1726.75 | 2497.8 | 576.4 | 208,010 | 859.0 | 1052.5 | `1.0000` |
| `default` | **`B1_worker_mpw`** | **1287.38** | **1482.79** | **2308.0** | **464.8** | 207,969 | 859.1 | 1052.6 | **`0.8469 [0.7691, 0.9325]` (5/5)** |
| `default` | `B2_async_mpw` (2h) | 1500.15 | 1688.22 | 2526.9 | 646.8 | 207,934 | 858.8 | 1232.1 | `1.0867 [0.7712, 1.5311]` (2/5) |
| `default` | `B3_async_touch` (2h) | 1507.81 | 1696.42 | 2522.5 | 620.6 | 207,895 | 858.8 | 1231.9 | `0.8838 [0.6400, 1.2205]` (3/5) |
| `default` | `B4_sync_par_mpw` | 1518.76 | 1707.75 | 2275.7 | 477.9 | 238,047 | 976.4 | 1051.7 | `0.9149 [0.6458, 1.2961]` (2/5) |
| `jcc32` | `B0_direct` | 1388.48 | 1576.12 | 2344.2 | 568.9 | 207,849 | 858.5 | 1051.9 | `1.0000` |
| `jcc32` | **`B1_worker_mpw`** | **1277.85** | **1475.66** | **2224.5** | **434.1** | 207,874 | 858.6 | 1051.6 | **`0.9252 [0.8759, 0.9773]` (5/5)** |
| `jcc32` | `B2_async_mpw` (2h) | 1427.69 | 1616.12 | 2365.2 | 644.5 | 207,902 | 858.6 | 1230.2 | `1.0412 [0.9951, 1.0895]` (1/5) |
| `jcc32` | `B3_async_touch` (2h) | 1393.98 | 1579.45 | 2359.0 | 627.9 | 207,931 | 858.8 | 1233.3 | `1.0313 [0.9451, 1.1253]` (2/5) |
| `jcc32` | `B4_sync_par_mpw` | 1497.10 | 1684.19 | 2213.5 | 486.2 | 238,108 | 976.7 | 1052.4 | `1.1015 [1.0683, 1.1358]` (0/5) |

---

## Part 3: Focused 7-Round Dual-Build Confirmation of `B1_worker_mpw_16m`

Because ungated `B1_worker_mpw` showed a `+7.7% / +10.8%` overhead on tiny 2 MB `random.bz2` (3 blocks of ~666 KiB, where populating an entire 666 KiB block before `copy_from_slice` spills 256 KiB L2), we gated `MADV_POPULATE_WRITE` on **`shape.capacity >= 16 MiB`** (`B1_worker_mpw_16m`, leaving `random` 2 MB and `text` 7.9 MB on the unmodified direct path) and ran a clean 7-round interleaved dual-build confirmation (`python3 research/whole-output-provisioning/confirm_b1.py`, raw data in `data/b1_confirm_raw.jsonl` and `data/b1_confirm_summary.json`):

| Build / Regime / Corpus | `B0_direct` API | `B1_worker_mpw_16m` API | API ratio [95% CI] (wins) | CPU ratio [95% CI] | `sys_s` (`B0 -> B1`) | Peak RSS (`HWM`) |
|---|---:|---:|---|---|---|---:|
| **`default/W4/wikidata-x4`** | 1015.53 ms | **966.40 ms** | **`0.9553 [0.9214, 0.9904]` (6/7)** | **`0.9447 [0.9220, 0.9679]`** | **`0.673x` (`468 -> 332 ms`)** | `870.9 -> 870.9 MiB` |
| **`default/W2/wikidata-x4`** | 1441.48 ms | **1341.73 ms** | **`0.9170 [0.8903, 0.9446]` (7/7)** | **`0.9321 [0.9183, 0.9462]`** | **`0.812x` (`565 -> 450 ms`)** | `858.2 -> 858.0 MiB` |
| **`jcc32/W4/wikidata-x4`** | 985.55 ms | **926.41 ms** | **`0.8931 [0.8225, 0.9698]` (7/7)** | **`0.9181 [0.8926, 0.9443]`** | **`0.686x` (`476 -> 305 ms`)** | `871.0 -> 871.0 MiB` |
| **`jcc32/W2/wikidata-x4`** | 1358.38 ms | **1280.36 ms** | **`0.9362 [0.9063, 0.9671]` (7/7)** | **`0.9329 [0.9080, 0.9586]`** | **`0.813x` (`547 -> 450 ms`)** | `858.0 -> 858.7 MiB` |
| `default/W4/text-x8` | 206.35 ms | 217.61 ms | `1.0293 [0.9379, 1.1297]` (3/7) | `1.0084 [0.9515, 1.0687]` | `0.955x` (`83 -> 75 ms`) | `112.6 -> 111.8 MiB` |
| `jcc32/W4/text-x8` | 193.57 ms | 196.51 ms | `1.0078 [0.9442, 1.0757]` (4/7) | `0.9949 [0.9441, 1.0485]` | `1.105x` (`68 -> 82 ms`) | `112.8 -> 113.2 MiB` |
| `default/W4/random` | 32.69 ms | 32.40 ms | `1.0073 [0.9245, 1.0974]` (3/7) | `0.9935 [0.9618, 1.0263]` | `1.154x` (`14 -> 17 ms`) | `22.2 -> 22.2 MiB` |
| `jcc32/W4/random` | 35.15 ms | 35.37 ms | `1.0180 [0.9859, 1.0512]` (3/7) | `1.0234 [0.9917, 1.0561]` | `0.967x` (`21 -> 20 ms`) | `22.3 -> 22.3 MiB` |

**Why `B1_worker_mpw_16m` works:**
1. **Kernel trap elimination (`sys_s -19% to -33%`):** Replaces ~205,000 individual 4 KiB hardware page-fault exceptions (ring-3 -> ring-0 exception entry, VMA lookup, PTE install, IRET) with ~1,724 batched `madvise(MADV_POPULATE_WRITE)` syscalls (one per ~500 KiB block inside `Work::Finish`).
2. **Hot-loop cache & branch-predictor preservation (`user_s -5% to -8%`):** Without `MADV_POPULATE_WRITE`, `buf.finish(dst, k)` is interrupted by a kernel fault handler every 4 KiB (~2 µs), polluting L1i/BTB/branch predictors inside `Q::spell` + tile CRC. Populating the block's interior pages once up front lets `buf.finish` execute fault-free into freshly zeroed pages.
3. **Zero structural downsides:** Zero extra threads, `+0.0 MiB` peak RSS, zero `VmPeak` growth (`RLIMIT_AS` 4/4 PASS), zero `mremap` `EFAULT`, zero THP direct-compaction hazard, and zero overhead on small streams (`< 16 MiB`).

---

## Part 4: Frozen Cooperative i9 Registration (`bench-direct-prefault-i9`)

- **Plan:** [`bench/cooperative/bench-direct-prefault-i9.json`](../../bench/cooperative/bench-direct-prefault-i9.json) (`schema: 2`, `purpose: "mechanism"`, `investigation: "whole-output-provisioning"`, 2 batches × 8 paired rounds, 1 warmup/batch, `batch_seconds: 900`, `budget_seconds: 1800`, `expect=15m`).
- **Regime:** Unpinned i9-10900K, 10 threads, `--settle 2 --unpinned --prespin-ms 100 --sysfs-state`, 60 s initial settle.
- **Single staged release executable (`i9/child.sh` + `i9/stage.py`):** Built once from exact `HEAD` (SHA-256 verified on every call, `GLIBC_TUNABLES` unset):
  1. `direct-plain` (`mibz2-whole-plain`): unmodified shipped `decode_parallel` direct contiguous route (`mpw_min_cap = 0`).
  2. `direct-worker-mpw` (`mibz2-whole-mpw`): identical direct contiguous route with `madvise(interior_4k(dst), MADV_POPULATE_WRITE)` inside `Work::Finish` when `shape.capacity >= 16 MiB` (`mpw_min_cap = 16,777,216`).
- **Corpora:** `corpora/wikidata.bz2` repeated 4× in-memory (838,800,784 B, hash `0bb184f44d120804`), `text-x8.bz2` (63,501,400 B), `text.bz2` (7,937,675 B), `random.bz2` (2,000,000 B).
- **Frozen scorer (`i9/score.py`):** Verifies registration digest, ready pin, roles, finality, batch digests, carry invariance (`--carry PIN`), exact byte counts and hashes, `used_direct == true` on the primary cell (`wikidata` 10T) and equal within every pair, `mpw_min_cap` arm assignment, and THP policy consistency. Classifies `direct-worker-mpw/direct-plain` as `ESTABLISHED-GAIN`, `GAIN-WITH-GUARDS:<flags>`, `NOT-ESTABLISHED`, or `SLOWER` on primary `api_s` with `PERFORMANCE-POLICY §2` guards over `text-x8`, `text`, and `random`. Mechanism diagnostic only; if bare-metal i9 confirms `ESTABLISHED-GAIN`, production `src/` integration follows as a B5-reviewed PR after `contiguous-large-output` (#3628) settles `src/placed/contiguous/budget.rs`.
- **Dry-run validation (`just validate-bench-direct-prefault-i9`):** `python3 -B research/whole-output-provisioning/i9/validate.py` validates the JSON, measure grid, frozen child digest, both `ab validate run` batch plans, `i9/test_score.py` (5/5 unit tests), and a live staged-child byte-exact smoke on `random.bz2`.

---

## Part 5: Arm (c) Consolidated Public API Recommendation (`needs_louis`, RULES D)

Combining our 838.8 MB `wikidata-x4` measurements (`C1_reuse_buf` repeat: `-28.7%` default / `-22.8%` median JCC-32B, `sys_s -85% to -88%`, `minflt -97%`, `drop_s 78 -> 0 ms`; `-10% to -13%` on `text-x4` and `random`; `C2_reuse_vec_clear` pays `+117 MiB` RSS and `+196 ms` on JCC-32B repeat) with PR #3634 (`ParallelDecoder`, persistent worker threads/scratch, `-46.2%` on 128 small files) and PR #3653 (`OutputBuf` + optional 4 KiB `MADV_FREE` `SlabPool`, THP opt-in only), the concrete Rust + Python API recommendation is recorded in `frontier/claims/whole-output-provisioning.toml`'s `needs_louis`:

1. **Tier 1 (recommended first, zero global state, zero THP hazard):**
   - Rust: `ParallelDecoder` (persistent threads + worker scratch) + `OutputBuf` (4 KiB demand-zeroed, zero `memset` on repeat, `as_slice`/`len`/`clear`/`shrink_to_fit`/`into_vec`) + `DecodeSliceError { BufferTooSmall, Decode(Error) }` with methods `decode(&mut self, data: &[u8]) -> Result<Vec<u8>, Error>`, `decode_into_buf(&mut self, data: &[u8], out: &mut OutputBuf) -> Result<usize, Error>`, `decode_into(&mut self, data: &[u8], out: &mut Vec<u8>) -> Result<usize, Error>`, and `decode_into_slice(&mut self, data: &[u8], dst: &mut [u8]) -> Result<usize, DecodeSliceError>`.
   - Python (`_mibz2`): `ParallelDecoder(threads=0)` + `decode_into(data, out)` accepting any writable buffer-protocol object (`bytearray` / `memoryview`) and returning bytes written (plus `OutputBuf` wrapper if desired).
   - Strict error safety: zero unverified bytes observable on any error or unwind (`valid_len = 0` + scrub/truncate).
2. **Tier 2 (optional follow-on):** `decode_pooled(&mut self, data: &[u8]) -> Result<DecodedBuf, Error>` backed by a 4 KiB `MADV_FREE` slab pool (opt-in THP only, never default).

## Reproduction

```sh
p=research/whole-output-provisioning
# 1. Stage and run full dual-build VM verification, strace, RLIMIT_AS, and screen
python3 "$p/stage.py" /tmp/wop-stage 19dc3bc561695b0b277dd36375bcac97c47a300a
cargo build --locked --release --manifest-path /tmp/wop-stage/Cargo.toml --target-dir /tmp/wop-target-default --example wop_probe
RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' cargo build --locked --release --manifest-path /tmp/wop-stage/Cargo.toml --target-dir /tmp/wop-target-jcc32 --example wop_probe
python3 "$p/run_screen.py"
python3 "$p/confirm_b1.py"
# 2. Dry-run validate the cooperative i9 recipe
python3 -B "$p/i9/validate.py"
# 3. Pre-dispatch carry check and post-receipt scoring
python3 "$p/i9/score.py" --carry "$(git rev-parse HEAD)"
python3 "$p/i9/score.py" "$BUNDLE_DIR" "$READY_PIN"
```
