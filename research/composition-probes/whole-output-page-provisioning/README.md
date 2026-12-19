# Whole-output page provisioning, `mremap` failure analysis, and economical growth

Investigation `decoder-composition--whole-output-page-provisioning`.
Cooperative physical i9 comparison: [`bench/cooperative/bench-direct-output-hugetlb-i9.json`](../../../bench/cooperative/bench-direct-output-hugetlb-i9.json) ([Part 5](#part-5-re-pinned-to-the-direct-route-bench-direct-output-hugetlb-i9)). The 0.5.29 plan of Part 4 was withdrawn before dispatch and is kept as [`withdrawn-bench-whole-output-hugetlb-i9.json`](withdrawn-bench-whole-output-hugetlb-i9.json).

No production source file, public API, default dispatch, or custom allocator port is changed on this branch. Every measured arm compiles from unmodified `origin/master` (`bda939ab8b042382faa663637ac253c88376947d`, whose `src/`, `Cargo.toml`, and `Cargo.lock` are byte-for-byte identical to `v0.5.29` `13b237d20a709695efcf6a3af989b752d162aa4a`).

## Context and decomposition of the 45.86 ms `#3437` gap

Completed physical `#3437` evidence (`origin/evidence` `0c3947eaf`, `pool-ideal-delivery/run-20261215T142829Z`) on the unpinned i9-10900K (Linux `6.8.0-57-generic`, Wikidata ×4 = 838,800,784 decoded bytes, 10 threads requested) establishes:

| Arm (`#3437` physical i9, Wikidata ×4, 10T) | Median wall (ms) | Process CPU (s) | `user_s` (r0) | `sys_s` (r0) | LLC load misses (r0) | Peak RSS (MiB) |
|---|---:|---:|---:|---:|---:|---:|
| `paid-lend` (pooled lent delivery) | **131.91** | 3.980 | 3.684 | 0.325 | 0.89M | 109.0 |
| `paid-stream` (streaming reader) | **151.52** | 4.009 | 3.712 | 0.284 | 1.77M | 126.6 |
| `paid-whole` (`decode_parallel`) | **177.77** | 6.006 | 4.633 | **1.372** | **5.81M** | 940.6 |

The **45.86 ms** gap splits into two distinct parts:
1. **19.61 ms** (`151.52 -> 131.91 ms`): streaming scanner (`StreamDecoder`) vs borrowed-input whole-block pool (`Pool`, 9 workers, zero cross-thread symbol handover).
2. **26.25 ms** (`177.77 -> 151.52 ms`): returning a newly allocated, owned 838.8 MB `Vec<u8>`. Process CPU rises by **+2.00 s**, of which **+1.09 s** is kernel system time (`sys_s` `0.284 -> 1.372 s`) from ~205,000 × 4 KiB first-touch page faults and zero-fills, plus **+0.92 s** user time and **+4.04M LLC load misses** from write-allocate copies and 14–15 threads competing on 10 physical cores.

Meanwhile:
- Completed physical `#3429` (`bench-whole-pool-parallel-copy-i9`, `origin/evidence` `3c590ec41`, Wikidata ×1 10T) scored `52.37 -> 51.80 ms` (`0.9962 [0.9802, 1.0125]`, `VERDICT NOT-ESTABLISHED`, CPU `+11.1%`, RSS `+4.4%`) under ordinary 4 KiB allocation.
- `#3466` (`decoder-composition--output-page-domains`, `bda939ab`) demonstrated on a 4-CPU Linux VM on Wikidata ×4 that `GLIBC_TUNABLES=glibc.malloc.hugetlb=1` on the unmodified pool cut minor faults from 212,408 to 8,786 and kernel system time from 1,185 ms to 370 ms (`0.7798` consumed ratio vs plain pool; `0.6534` vs `decode_parallel`), matching custom 2 MiB-extent interior `MADV_HUGEPAGE` + non-temporal stores (`1.0051 [0.9661, 1.0457]`). `#3466` also exposed a severe `mremap` `EFAULT` regression (`2.84×`) when interior `MADV_HUGEPAGE` meets `Vec` growth, and left the controlled workstation comparison unregistered.
- Active investigations not duplicated here: `#3430` (`decoder-composition--pool-contiguous-output`, direct RLE1 placement, batch 1/2 archived on i9 queue) and `decoder-composition--whole-spare-prefix` (active hold on `checked-epoch-prefix-write`).

## Part 1: Root cause of the `#3466` `mremap` `EFAULT` failure

Reproducible diagnostic: `python3 research/composition-probes/whole-output-page-provisioning/investigate_mremap.py` (compiled from `mremap_probe.rs`, exact Wikidata ×4 `Vec` geometry: first epoch `4 × 47,419,732 = 189,678,928 B`, target `838,800,784 B`, Linux KVM, glibc 2.39, THP `enabled=[madvise] defrag=[madvise]`; raw outputs in `data/mremap_results.json` and `data/mremap_traces.json`).

| Mode | API (ms) | +Fold (ms) | `sys_s` (ms) | Minor faults | `VmPeak` (MiB) | `VmHWM` (MiB) | `AnonHuge` (MiB) | VMAs | `mremap` `EFAULT` | `mremap` OK |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ordinary` | 639.6 | 721.0 | 440.7 | 204,794 | 1,450.3 | 801.0 | 0.0 | 1 | 0 | 4 |
| `ordinary+hugetlb` | 228.4 | 304.9 | 205.0 | 2,268 | 1,452.2 | 802.4 | 74.0 | 1 | 0 | 4 |
| `interior_madvise_grow` | 2,851.7 | 2,933.9 | 2,269.5 | 326,505 | 2,173.9 | 1,448.1 | 76.0 | 2 | **3** | 1 |
| `interior_then_nohugepage` | 2,763.2 | 2,842.6 | 2,184.0 | 326,001 | 2,173.9 | 1,448.2 | 76.0 | 2 | **3** | 1 |
| `single_reserve_hit` | 211.3 | 288.8 | 171.4 | 580 | 1,088.5 | 801.7 | 798.0 | 2 | 0 | 1 |
| `single_reserve_underestimate` | 667.0 | 747.5 | 502.8 | 129,015 | 1,503.2 | 1,001.1 | 298.0 | 2 | **1** | 1 |
| `econ_two_step` | 624.2 | 708.1 | 470.5 | 204,793 | 843.1 | 801.0 | 0.0 | 1 | 0 | 2 |
| `econ_two_step+hugetlb` | **210.3** | **286.6** | **188.4** | **1,007** | **845.0** | **801.3** | **616.0** | **1** | **0** | **2** |

Key findings from `strace -qq -e trace=mremap,madvise` and `/proc/self/maps`:
1. **Why `mremap` fails with `EFAULT`**: glibc allocates large `Vec` buffers via a single `mmap` VMA (`base = ptr - 16`, page-aligned). Calling `madvise(aligned_2m_interior, len, MADV_HUGEPAGE)` on a subrange splits that VMA into 2–3 VMAs with distinct `vm_flags`. On growth, glibc calls `mremap(base, old_size, new_size, MREMAP_MAYMOVE)`; Linux `vma_to_resize()` rejects any grow/move spanning multiple VMAs (`vma->vm_end - addr < old_size`) with `-1 EFAULT`. glibc then falls back to `malloc` + `memcpy` + `munmap`, causing a **4.46× slowdown** and **+647 MiB peak RSS** (`801 -> 1,448 MiB`). Shrink-in-place still succeeds because shrinking only unmaps the tail.
2. **Why `MADV_NOHUGEPAGE` cannot repair it**: `MADV_NOHUGEPAGE` sets `VM_NOHUGEPAGE` rather than clearing `VM_HUGEPAGE` back to default (`0`). The interior VMA still has incompatible flags, never merges with its unaligned head/tail, and all 3 growth `mremap`s still return `EFAULT` (`2,763 ms`, `1,448 MiB` RSS).
3. **Why single-reservation interior advice remains hazardous**: any stream exceeding the upfront guess (`single_reserve_underestimate`: 500 MiB guess on 839 MiB output) triggers `EFAULT`, +200 MiB RSS, 129k faults, and regresses past ordinary 4 KiB allocation (`667 vs 640 ms`).
4. **Why `GLIBC_TUNABLES=glibc.malloc.hugetlb=1` never hits `EFAULT`**: glibc owns the exact `mmap` base and length and calls `madvise(mm_base, mm_len, MADV_HUGEPAGE)` over the **entire** VMA (`VMAs = 1`), so **4/4 `mremap`s succeed with 0 `EFAULT`** (`-98.9%` faults, `-53.5%` sys time, `2.80×` faster write+fault).
5. **Why `ordinary+hugetlb` retained only 74–120 MiB `AnonHugePages` in `#3466`**: when `mremap(..., MREMAP_MAYMOVE)` relocates a mapping to a new virtual address with a different `addr % 2 MiB` alignment (e.g. `0x7f37381f7000 -> 0x7f372182e000`), Linux splits already-faulted 2 MiB PMDs into 4 KiB PTEs (zero-copy, zero re-fault), leaving only the last epoch (`838.8 - 758.7 = 80 MB`) as live 2 MiB PMDs.
6. **How economical two-step fallible growth (`econ_two_step+hugetlb`) solves both `VmPeak` and PMD survival without `unsafe` or `madvise`**: keeping the shipped `4×` first epoch and jumping once via fallible `try_reserve_exact` to the online-estimated total (+8% margin, falling back to doubling on `Err`) cuts `VmPeak` by **41.8%** (`1,452 -> 845 MiB`), halves minor faults (`2,268 -> 1,007`), retains **616 MiB of live 2 MiB `AnonHugePages`** for downstream consumers (8.3× more than doubling), and has **0 `EFAULT`** and **0 new `unsafe`**.

## Part 2: Constrained-allocation (`RLIMIT_AS`) preservation

Reproducible suite: `python3 research/composition-probes/whole-output-page-provisioning/rlimit_probe.py` (raw data in `data/rlimit_results.json`).

- **All three `#3294` / `#3430` 680 MiB `RLIMIT_AS` pressure fixtures (`bzh9-1m-80m`, `bzh1-1m-80m`, `bzh9-64k-80m`) passed 24/24 across every arm** (`stock-plain`, `stock-hugetlb`, `stock-econ-*`, `pool-plain`, `pool-hugetlb`, `pool-econ-*`) with exact output hash parity. `glibc.malloc.hugetlb=1` added at most 0–2 MiB to `VmPeak` and `VmHWM` while reducing minor faults 4–5×.
- **Real corpora under tight `RLIMIT_AS`**:
  - `random` (256 MiB) and `text` (256 MiB): **16/16 PASS** across all arms.
  - `text-x8` (384 MiB): `stock-plain` and `stock-hugetlb` aborted on doubling (`76.3 MB`), whereas all four `pool-*` arms and `stock-econ-hugetlb` **PASSED**.
  - `wikidata-x1` (680 MiB): `stock-*` and ordinary-doubling `pool-*` aborted on the 379 MB doubling step, whereas **`pool-econ-plain` and `pool-econ-hugetlb` BOTH PASSED** (`VmPeak = 589–591 MiB < 680 MiB`, `VmHWM = 228 MiB`, `AnonHugePages = 162 MiB`, `minflt = 6,472 vs 58,893`).

Conclusion: `GLIBC_TUNABLES=glibc.malloc.hugetlb=1` preserves constrained-allocation behaviour, and fallible online-guided growth (`assemble_guided`) strictly improves survival under tight `RLIMIT_AS`. No custom allocator port is justified before obtaining physical i9 data on the allocator-only contrast.

## Part 3: Local Linux VM engineering diagnostic (2-vCPU KVM; no i9 claim)

Reproducible script: `python3 research/composition-probes/whole-output-page-provisioning/local_screen.py` (6 shuffled paired rounds after 1 warmup per corpus, 2 threads, full output hash verified on every run; raw rows in `data/vm_screen_raw.jsonl`, summary in `data/vm_screen_summary.json`).

| Corpus (bytes) | Arm | Median API (ms) | Median wall (ms) | `user_s` (ms) | `sys_s` (ms) | Minor faults | `VmHWM` (MiB) | `VmPeak` (MiB) | `AnonHuge` (MiB) | API ratio vs `stock-plain` [95% CI] |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `wikidata-x4` (838.8 MB) | `stock-plain` | 3,133.6 | 3,343.0 | 3,459.2 | 1,056.9 | 242,397 | 903.8 | 2,008.6 | 0.0 | `1.0000` |
| `wikidata-x4` | `stock-hugetlb` | 3,888.6 | 4,020.0 | 3,238.7 | 2,657.3 | 19,089 | 906.0 | 2,011.9 | 106.0 | `1.3448 [1.0539,1.7160]` |
| `wikidata-x4` | `pool-plain` | 2,548.5 | 2,751.5 | 2,820.0 | 889.8 | 220,874 | 863.1 | 1,861.4 | 0.0 | `0.7893 [0.6459,0.9647]` |
| `wikidata-x4` | `pool-hugetlb` | 2,736.1 | 2,864.4 | 2,582.1 | 1,437.6 | 6,999 | 862.0 | 1,859.4 | 106.0 | `0.9464 [0.6690,1.3387]` |
| `wikidata-x4` | `pool-econ-hugetlb` | 4,399.9 | 4,586.1 | **2,523.3** | 3,880.8 | **6,490** | **861.6** | **1,278.4** | **649.0** | `1.2727 [0.8506,1.9043]` |
| `wikidata-x1` (209.7 MB) | `stock-plain` | 767.5 | 827.0 | 904.8 | 191.6 | 73,879 | 258.3 | 882.0 | 0.0 | `1.0000` |
| `wikidata-x1` | `stock-hugetlb` | 782.5 | 816.1 | 844.4 | 186.9 | 16,441 | 265.9 | 882.2 | 28.0 | `1.1219 [0.9326,1.3496]` |
| `wikidata-x1` | `pool-plain` | 633.8 | 692.0 | 691.7 | 181.6 | 58,329 | 228.5 | 773.2 | 0.0 | `0.8490 [0.7305,0.9868]` |
| `wikidata-x1` | `pool-hugetlb` | 744.6 | 781.1 | 630.8 | 340.4 | 6,256 | 228.7 | 740.1 | 28.0 | `1.0466 [0.7268,1.5071]` |
| `wikidata-x1` | `pool-econ-hugetlb` | **564.9** | **597.0** | 647.7 | **114.4** | **5,793** | 229.1 | **589.0** | **162.0** | `0.8085 [0.6408,1.0201]` (wall `0.7845 [0.6274,0.9810]`) |
| `text-x8` (63.5 MB) | `stock-plain` | 356.9 | 378.9 | 453.2 | 88.3 | 28,502 | 105.4 | 590.1 | 0.0 | `1.0000` |
| `text-x8` | `stock-hugetlb` | 357.2 | 370.2 | 435.4 | 77.3 | 9,195 | 105.8 | 590.9 | 29.0 | `1.0278 [0.7724,1.3677]` |
| `text` (7.9 MB) | `stock-plain` | 77.1 | 79.9 | 61.8 | 28.6 | 8,494 | 30.3 | 516.2 | 0.0 | `1.0000` |
| `text` | `stock-hugetlb` | 74.6 | 77.9 | 59.0 | 27.7 | 6,723 | 32.7 | 538.5 | 1.0 | `1.0217 [0.6945,1.5031]` |
| `random` (2.0 MB) | `stock-plain` | 54.3 | 56.6 | 50.3 | 16.9 | 6,096 | 21.5 | 486.9 | 0.0 | `1.0000` |
| `random` | `stock-hugetlb` | 52.8 | 54.7 | 47.6 | 17.4 | 5,016 | 21.6 | 514.3 | 0.0 | `0.9835 [0.8412,1.1499]` |

Key engineering observations from the VM diagnostic (and why physical i9 data is indispensable):
1. **Deterministic mechanism signatures replicate cleanly**: `hugetlb=1` cuts Wikidata ×4 minor faults by **92–97%** (`242k -> 19k` stock, `221k -> 6.5k` pool-econ), cuts user CPU across every arm (`3,459 -> 3,239 ms` stock, `2,820 -> 2,523 ms` pool-econ), and adds only `+0.1` to `+2.4 MiB` peak RSS on `random`, `text`, and `text-x8`. `pool-econ-hugetlb` cuts Wikidata ×4 `VmPeak` by **-730 MiB (-36.4%)**, cuts `VmHWM` by **-42.2 MiB**, and preserves **649 MiB** of live `AnonHugePages` into the returned `Vec` (vs 106 MiB under ordinary doubling).
2. **Host-specific THP defrag/reclaim hazard exposed**: On this 7.8 GiB KVM guest (`thp_defrag=[madvise]`), `sys_s` on 839 MiB huge-page allocations swung wildly from `331 ms` (round 5 `pool-hugetlb`, `api = 1,951 ms`) to `5,658 ms` (round 5 `stock-hugetlb`) — even with `copiers=0` (single writer: `5,433 -> 1,641 -> 785 ms` across consecutive runs) — whereas on `wikidata-x1` (210 MiB, fitting free order-9 buddy blocks) `pool-econ-hugetlb` cut `sys_s` by `-40%` (`191.6 -> 114.4 ms`) and wall to `0.7845 [0.6274,0.9810]`. This confirms why elapsed huge-page verdicts cannot be extrapolated from a small-RAM VM and why the physical 128 GB i9 comparison MUST record `sys_s`, `minflt`, `AnonHugePages`, and `thp_defrag` alongside `api_s` and `wall`.
3. **Direct RLE1 placement and zero-copy input note**: Direct RLE1 placement (`#3430`, batch 1/2 archived on i9) and `checked-epoch-prefix-write` (`decoder-composition--whole-spare-prefix`, active hold) are not duplicated here; allocator huge-page provisioning is orthogonal to both because even zero-copy direct placement still faults 838.8 MB of fresh destination pages.

## Part 4: Frozen physical i9 comparison (`bench-whole-output-hugetlb-i9`), withdrawn before dispatch

Withdrawn on 18 December 2026, never queued or run; superseded by Part 5. The original registration text follows unchanged.


Cooperative schema-2 mechanism plan: `bench/cooperative/bench-whole-output-hugetlb-i9.json`.
- **Target regime**: unpinned i9-10900K, 10 threads requested, `--settle 2 --unpinned --prespin-ms 100 --sysfs-state`, 60 s initial settle.
- **Budget**: 2 batches × 8 paired rounds (16 paired rounds total, 1 discarded warmup per batch), `batch_seconds: 900`, `budget_seconds: 1800`, `investigation_budget_seconds: 1800` (~16 min expected).
- **Single staged release executable**: `child.sh` builds one staged `ab` from exact `HEAD` (unmodified `src/`, `Cargo.toml`, `Cargo.lock`, `examples/ab.rs` relative to `baseline`) in the first discarded warmup, verifies its SHA-256 on every invocation, and execs the same binary for all five arms:
  1. `stock-plain`: shipped `decode_parallel`, `GLIBC_TUNABLES` unset.
  2. `stock-hugetlb`: shipped `decode_parallel`, `GLIBC_TUNABLES=glibc.malloc.hugetlb=1` (**primary allocator-only contrast**).
  3. `pool-plain`: borrowed-input whole-block pool (`Pool`) + shipped `whole::assemble`, `GLIBC_TUNABLES` unset.
  4. `pool-hugetlb`: borrowed-input whole-block pool (`Pool`) + shipped `whole::assemble`, `GLIBC_TUNABLES=glibc.malloc.hugetlb=1` (**2×2 interaction: does huge-page provisioning unlock pooled scheduling?**).
  5. `pool-econ-hugetlb`: borrowed-input whole-block pool (`Pool`) + fallible online-guided growth (`whole::assemble_guided`), `GLIBC_TUNABLES=glibc.malloc.hugetlb=1` (**tests economical two-step growth + surviving 2 MiB PMDs into downstream verification**).
- **Corpora**:
  - `corpora/wikidata.bz2` (`82f65ace...`) repeated 4× in-memory before `marks().read` inside every child (**838,800,784 B**, exact `#3437` Wikidata ×4 stream, `ab` hash `0bb184f44d120804`, SHA-256 `02949df2...`).
  - `text-x8.bz2` (63,501,400 B), `text.bz2` (7,937,675 B), `random.bz2` (2,000,000 B) — exact `#3429`/`#3430` guards.
- **Metrics recorded on every run**: `api_s` (complete API latency to returned owned `Vec<u8>`), `read_s`, `verify_s`, `wall` (complete consumed latency through full hash), `cpu`, `user_s`, `sys_s`, `minflt`, `majflt`, `rss_kb`, `vm_hwm_kib`, `vm_peak_kib`, `anon_huge_kib` (read while returned `Vec` is still live), `thp_enabled`, `thp_defrag`, `glibc_tunables`, `used_pool`, `out`, `hash`.
- **Frozen verification & decision rule (`score.py`)**:
  - Pre-dispatch: `python3 score.py --carry PIN` must pass.
  - Post-receipt: verify final bundle SHA-256, run `python3 score.py EXTRACTED_BUNDLE PIN`.
  - Primary cell: **Wikidata ×4 at 10T, `api_s`** (with `wall`, `sys_s`, `minflt`, `rss_kb`, `vm_peak_kib`, `anon_huge_kib`, and `PERFORMANCE-POLICY §2` primary/secondary/RSS guards across `text-x8`, `text`, `random`).
  - Seven pre-registered paired contrasts (`stock-hugetlb/stock-plain`, `pool-hugetlb/pool-plain`, `pool-plain/stock-plain`, `pool-hugetlb/stock-hugetlb`, `pool-hugetlb/stock-plain`, `pool-econ-hugetlb/pool-hugetlb`, `pool-econ-hugetlb/stock-plain`) each classify as `ESTABLISHED-GAIN` (95% CI upper < 1 on primary API and all §2 guards clear), `GAIN-WITH-GUARDS:<flags>`, `NOT-ESTABLISHED`, or `SLOWER`.
  - Mechanism diagnostic only — no production default change or adoption authority without a separate production comparison and ordinary gates.

## Part 5: Re-pinned to the direct route (`bench-direct-output-hugetlb-i9`)

**Why Part 4 was withdrawn.** Every Part 4 arm staged the 0.5.29 tree. Since then 0.5.31 to 0.5.33 shipped a direct contiguous route for `decode_parallel` on the i9 unpinned from ten threads: the exact output length is learnt early, the destination is reserved once (`src/placed/contiguous.rs`, `try_reserve_exact`) and workers spell straight into it (0.5.33: 145.6 ms, 5.76 GB/s on Wikidata x4 at 10T). The destination never grows, so the `mremap` hazard of Parts 1–2 cannot arise there, and the pooled assembly arms price a route that no longer ships. Running Part 4 would have spent i9 time on two superseded routes.

**What remains open.** The [17 December x4 ledger](../../../frontier/deltas/2026-12-17-x4-core-ms-ledger.md) found first-touch provisioning of the fresh 838 MB destination to be about 17% of in-API core-ms on the VM, and a whole-destination `MADV_HUGEPAGE` arm cut faults 99% with no core-ms gain: zeroing moved to the first toucher of each 2 MiB page. The [direct-route wall ledger](../../../frontier/deltas/2026-12-17-direct-route-wall-ledger.md) measured the same advice at 0.931 [0.902, 0.960] wall on 0.5.32 at W = 4 (missing its frozen bar). Both left the i9 split between trap overhead and zeroing to this investigation. `GLIBC_TUNABLES=glibc.malloc.hugetlb=1` makes glibc advise the whole `mmap` chunk that backs the direct destination. It is the allocator-only form of that advice, needs no source change, and can be measured on the shipped binary.

**Question.** On the shipped direct route (unpinned i9-10900K, Wikidata x4 = 838,800,784 B, 10 threads), does whole-chunk huge-page advice reduce complete API latency, and how much kernel time does it remove per eliminated fault?

**Plan.** [`bench/cooperative/bench-direct-output-hugetlb-i9.json`](../../../bench/cooperative/bench-direct-output-hugetlb-i9.json), schema 2, purpose `mechanism`, the same regime, corpora, rounds and budget as Part 4 (2 batches x 8 paired rounds, 1 warmup per batch, `batch_seconds` 900, `budget_seconds` 1800), two arms:

1. `direct-plain`: production `decode_parallel`, `GLIBC_TUNABLES` unset.
2. `direct-hugetlb`: the same binary and call, `GLIBC_TUNABLES=glibc.malloc.hugetlb=1`.

[`direct/child.sh`](direct/child.sh) builds one staged release `ab` at the ready pin with [`direct/stage.py`](direct/stage.py), checks its SHA-256 on every call and runs the arm `mibz2-whole-traced` for both. The staged `decode_parallel_traced` is production `decode_parallel` returning which route produced the output. The staging touches only the staged copy: it adds that function and the Part 4 page telemetry (`user_s`, `sys_s`, `minflt`, `majflt`, `vm_hwm_kib`, `vm_peak_kib`, live `anon_huge_kib`, THP policy, tunable), with `used_pool` renamed `used_direct`. Production `src/`, `examples/`, `Cargo.*` at the ready pin are identical to the baseline.

**Frozen rule** ([`direct/score.py`](direct/score.py)). Every run must be byte-exact (hash and length per corpus), carry the right tunable, keep one THP policy and take the same route in both arms of each pair. The primary cell must take the direct route in both arms; a refusal there invalidates the bundle. The single contrast `direct-hugetlb/direct-plain` is classified by Part 4's unchanged `classify_contrast`: `ESTABLISHED-GAIN`, `GAIN-WITH-GUARDS:<flags>`, `NOT-ESTABLISHED` or `SLOWER` on primary `api_s`, with the PERFORMANCE-POLICY §2 guards over `text-x8`, `text` and `random`. The report adds one descriptive line that is not part of the verdict: system time saved per eliminated fault, and the system time that remains. Mechanism diagnostic only; no adoption, default or production change follows from it.

**Local check (4-vCPU VM, not evidence).** The staged binary decoded Wikidata x4 byte-exact under both arms (`0bb184f44d120804`, 838,800,784 B). With `hugetlb=1`, minor faults fell from 229,169 to 13,408 and `sys_s` from 0.513 to 0.404 s, with 116 MiB of live `AnonHugePages`. `used_direct` was `false` here: the direct route is admitted only on the i9 cell, which is why the rule requires it on the primary cell. The direct destination comes from `alloc_zeroed` (`src/demand_zero.rs`), which is glibc `calloc`; a C check on glibc 2.39 confirmed that the tunable advises such a chunk (838,800,784 B `calloc`, every page touched: 0 kB `AnonHugePages` without it, 817,152 kB with it), so the arm exercises the shipped allocation. Synthetic scorer tests: `python3 direct/test_score.py`.

**Re-registration, 18 December 2026 (before any queue row or run).** Queue reconciliation after #3478 merged refused the reviewed pin because the plan declared no `validate-bench-direct-output-hugetlb-i9` dry run. Writing it exposed a defect the review and the local smoke had missed: `ab` asks every external child `validate --arms ARM` before it runs (`RunArm::parse`, in `ab run` as well as `ab validate run`), and the registered `direct/child.sh` accepted only `child ...` and exited 2. The i9 run would have stopped on its first call. The child now builds the same staged binary and lets it answer for `mibz2-whole-traced`; the `child` path, the arms, the staging and the binary it runs are unchanged. The plan's `candidate` role moves to the commit carrying the fixed child, and its `builds` digest follows it. Question, arms, corpora, grid, budget and frozen rule are unchanged. [`direct/validate.py`](direct/validate.py) (`just validate-bench-direct-output-hugetlb-i9`) plans both batches with `ab validate`, runs the scorer's tests and decodes the random guard once per arm through the real staged child, checking bytes, route field and tunable. It does not check carry against the roles, since it also runs on later master commits; `direct/score.py --carry PIN` does that before dispatch. The earlier review (6415695470 at 113a4314) does not cover this pin, so a fresh independent exact-head review is required before the completion row.

## Reproduction

```sh
p=research/composition-probes/whole-output-page-provisioning
# 1. mremap EFAULT & glibc.malloc.hugetlb=1 mechanism traces
python3 "$p/investigate_mremap.py" "$p/data"
# 2. Stage, unit-test, and build release harness
python3 "$p/stage.py" target/wopp-check
cargo test --locked --manifest-path target/wopp-check/Cargo.toml --lib pooled::whole_pool::
cargo build --locked --release --manifest-path target/wopp-check/Cargo.toml --example ab
# 3. Constrained-allocation RLIMIT_AS suite
python3 "$p/rlimit_probe.py" target/wopp-check/target/release/examples/ab "$p/data/rlimit_results.json"
# 4. Scorer tests and pre-dispatch carry verification
python3 "$p/test_score.py"
python3 "$p/score.py" --carry "$(git rev-parse HEAD)"
# 5. After final i9 receipt and SHA-256 verification
python3 "$p/score.py" "$BUNDLE_DIR" "$READY_PIN"   # Part 4 (withdrawn)
# 6. Part 5: staged direct-route harness, scorer tests, carry and final score
python3 "$p/direct/stage.py" target/wodp-check/source
cargo build --locked --release --manifest-path target/wodp-check/source/Cargo.toml --example ab
python3 "$p/direct/test_score.py"
python3 -B "$p/direct/validate.py"
python3 "$p/direct/score.py" --carry "$(git rev-parse HEAD)"
python3 "$p/direct/score.py" "$BUNDLE_DIR" "$READY_PIN"
```
