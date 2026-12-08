# Text's extra TLB shootdowns have two sources, and neither can pay for its worker-CPU cliff

In one line: on text, the TLB-shootdown IPIs that grow with the worker count come from glibc's mmap path at one thread (buffers ratcheting up through `mremap(MREMAP_MAYMOVE)`) and from a second, arena-side source at two threads or more. Even at about 600 a decode they cost a few milliseconds, against the ~77 ms of extra worker CPU the i9 shows on text. The kernel memory-management route is therefore bounded out as the main cause of `fallback-walk-footprint`'s cliff, leaving its L3 reading as the live candidate.

- **Claim:** `explore` (recurring). It follows up the open question in `docs/notebook/2026-11-28-explore-text-walk-concurrency.md`, which found text's shootdown IPIs growing with k (28, 159, 465, 631 at k = 1..4) with their "source not identified", and which could not separate L3 misses from "kernel memory-management contention" (`fallback-walk-footprint`, question (1)).
- **Machine:** 4-vCPU Xeon @ 2.30 GHz VM with **504 MiB L3** and no PMU. With that L3 the VM cannot show an L3 cliff at all, so it tests only the kernel half.
- **Build:** master `34160f8a` (v0.5.21 candidate), default features. The probe is `probe.rs` (`probe.Cargo.toml`): one `decode_parallel(data, t)` a process, with `getrusage(RUSAGE_SELF)` deltas (user, sys, minflt, context switches) around the call. Corpora: `ab gen DIR 8` (text 31.5 MB out, random 16 MB out). The IPI count is the delta of `/proc/interrupts`' `TLB` row (all CPUs) around each process.

## 1. On this VM, text's extra kernel time is per worker, and the same as random's

`rusage.jsonl`, 12 interleaved rounds, medians:

| corpus | t | wall ms | user ms | sys ms | minflt |
|---|---:|---:|---:|---:|---:|
| text | 1 | 94.4 | 113.0 | 23.8 | 12,833 |
| text | 4 | 47.7 | 123.5 | 31.9 | 22,094 |
| text | 8 | 54.8 | 128.9 | 42.6 | 29,967 |
| random | 1 | 164.2 | 204.6 | 14.7 | 12,689 |
| random | 4 | 72.2 | 214.1 | 27.3 | 20,224 |
| random | 8 | 81.0 | 206.8 | 40.5 | 26,026 |

User CPU is flat in t on both. Sys grows by about 2-3 ms and about 2,000-2,400 faults a worker on both: the worker's first touch of its scratch, as the lifecycle dissection found. At t = 4, text's sys is 31.9-37.8 ms against random's 27.3-37.3 across the two runs here. Nothing on this machine is text-specific at the kernel level beyond the IPIs below.

## 2. The IPIs: an mmap-path source, then an arena-side one

`strace -f -e mremap,munmap,madvise` on one process each:

| corpus | t = 1 | t = 2 | t = 4 |
|---|---:|---:|---:|
| text `mremap` | 10 | 16 | 34 |
| random `mremap` | 2 | 2 | 1 |

At t = 4 each text worker issues about seven moving `mremap`s: its decoded-block buffer ratcheting 0.914 → 0.97 → 1.05 → 1.1 MiB as later blocks' RLE1 output is longer, a doubling Vec at 0.6-0.8 → 1.2-1.6 MiB, and the fallback `tt` doubling 3.43 → 6.87 MiB (the "reserved twice over" of the heap census). Random's Column route issues almost none. A moving `mremap` rewrites page tables and flushes the TLB on every CPU where the process is running.

Then the test, `ipi.txt`, 7 interleaved rounds, medians. `big` is `MALLOC_MMAP_THRESHOLD_ = MALLOC_TRIM_THRESHOLD_ = 256 MiB`: no chunk is mmapped, so growth is an in-arena realloc and there is no `mremap`.

| corpus | env | t = 1 | t = 2 | t = 4 |
|---|---|---:|---:|---:|
| text | default | 88 | 161 | 243 |
| text | big | **6** | 152 | **581** |
| random | default | 28 | 38 | 51 |
| random | big | 6 | 7 | 8 |

- At t = 1 the whole excess goes with the mmap path (88 → 6). It is the `mremap`/`munmap` of ratcheting buffers.
- From t = 2 a second source remains, and the arena-only allocator **raises** it at t = 4 (243 → 581). Random has no such source (8). This fits the arena side of cross-thread traffic: a block's buffers are freed by a thread other than the one whose arena holds them, and the arena's trim (`MADV_DONTNEED` on a non-main heap) flushes every CPU. It is not identified here: there is no tracing of `free` callers.
- The wall and CPU barely move between `default` and `big` (text t = 4: 57.5 against 57.8 ms wall, sys 37.8 against 49.5 ms; the extra sys under `big` follows its extra faults, 21.6k → 25.6k).

## 3. Why this bounds the kernel route out

One shootdown costs its sender microseconds (an IPI to each CPU running the process and a wait for the acknowledgements) and each receiver an interrupt. On text the i9 rows of `f8b21e4` (recalibrate-0518, SHA-256 `51fb951b…97f2`, re-read here and matching its `.sha256`) show **W = 239 → 316 ms** for the same eight workers on 8 against 10 pinned cores (random 245 → 229, Wikidata 1,352 → 1,363). At the ~600 shootdowns a decode seen here, even 5 µs each is 3 ms, an order of magnitude short of the 77 ms to explain. The extra faults are per worker, not per active core, so they cannot follow the core count either. What still can is shared-cache pressure from concurrent fallback walks, which the claim's footprint arithmetic predicts (about 6 MiB touched a walk against a 20 MiB L3).

## What follows

- **For `fallback-walk-footprint` (idea):** question (1)'s kernel-memory-management alternative is bounded, not just unmeasured: on text it is at most a few ms a decode. The PMU cell still decides L3 misses against DRAM bandwidth, and it should add the user/sys split it already names. Small and incidental: the buffer ratchets and the `tt` doubling are unneeded `mremap`s that an exact reservation (`segmented-scratch-rss-trim`'s own change) would remove. They are a hygiene item, not a lever.
- **Stale premise elsewhere:** `frontier/DECODER.md` ("No 8-worker tie") and `multistream-head-split`'s narrowing of 29 November still attribute text's wall to "the per-call lifecycle term". The 28 November walk-concurrency note had already ruled that out: random shares the lifecycle and its worker CPU stays flat. For `multistream-head-split`, the split oracle at c = 10 runs about ten concurrent text walks. On the walk-concurrency reading it meets the same cliff, so its W is inflated, not the c = 4 value scaled. Its grid (c = 2, 4, 6, 8, 10) already records c = 6, where fewer walks overlap. That is a prediction made before data, not a change to its frozen rule.
- **Not done:** no i9 run; no PMU; no tracing of which `free` triggers the arena-side shootdowns; one VM, two corpora.
