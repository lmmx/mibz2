# i9 sustainable bandwidth: a measured byte budget for 83.88 ms

Investigation `decoder-composition--i9-bandwidth-budget` (lead 7, fourth strand, of the
`decoder-composition` programme). Diagnostic only: it measures the machine, not the decoder, and
decides nothing in production.

## Question

The destination is 83.88 ms for 838,800,784 decoded bytes on Wikidata x4 (10 GB/s). The floor run
(`docs/journal/2026-11-24-algorithm-level/ideal-parts/results/floor/report.txt`) puts the all-real
decode at about 3.0 GB of memory traffic and the arm with everything ideal except output delivery
at about 0.9 GB. The programme's byte budget is an estimate, "B_max is about the sustainable bandwidth
times 83.88 ms, roughly 1.8 to 2.9 GB per decode depending on access pattern", built from the
DDR4-2666 dual-channel peak (42.7 GB/s) and a guess that random access reaches about half of it.

What does the i9 actually sustain, at 1 to 20 threads, for:

- streaming reads;
- ordinary stores (write-allocate: each new line is read for ownership before it is written);
- non-temporal stores (no read for ownership);
- copies with ordinary and with non-temporal stores, and glibc `memcpy`;
- random 64-byte line reads along K = 1, 4, 16, 32 independent dependent chains?

and so what is the byte budget per decode at 83.88 ms, and what does writing the 838.8 MB output
alone cost at each store kind?

## Prior attempts

- `bz2k bandwidth` (docs/journal/2026-10-27-compute-frontier.md, table "sequential read"): one-core
  10.3 GB/s and four-core 33.5 GB/s sequential reads. Reads only, no thread sweep past four, no
  writes or random access, an older kernel and BIOS.
- The knee and ten-worker IMC runs (docs/journal/2026-11-18-astra-d-memory.md, "i9 measurements")
  report 24.8 GB/s at 75% and 28.6 GB/s at 85.7% "of the measured ceiling" (about 33 GB/s). That
  ceiling is a decoder-traffic mix, not separated by access kind.
- The early-warning contention fingerprint's DRAM streamer (docs/journal/2026-10-28-early-warning.md)
  ran on CI EPYC runners, not the i9.
- The output-side review (docs/journal/2026-10-27-output-side.md, section 5) found no streaming
  boundary on the decode path for non-temporal stores then; the delivery journal
  (docs/journal/2026-11-24-algorithm-level/delivery/README.md) saw a contiguous 839 MB output
  `Vec` drop to 4.43–5.54 GB/s from write-allocate and dirty writeback, on a VM.

What is new here: the i9's write-allocate against non-temporal cost, copy and random-line
throughput by in-flight depth, all thread counts through 20, in one frozen run.

## Probe

`bw.c` (C, SSE2 only, `cc -O2 -pthread`; a measurement tool, not decoder code, so no Rust
`unsafe` is added anywhere). One process allocates, per thread, two 64 MiB regions (three times the
20 MiB shared L3 at one thread), faults every page, and builds one random single cycle (Sattolo)
over the chase region's lines. It then runs the whole grid: every round in a fresh seeded order,
every cell spawning its threads unpinned (as the decoder runs) behind one barrier, timed from the
earliest thread start to the latest thread end. A built-in `SELFTEST` checks every kernel's bytes,
the read fold and the cycle's period and order before any timing.

Logical bytes: reads and stores count once; copies count the bytes read plus the bytes written;
a chase access counts one 64-byte line. These are bytes the program asks for, not DRAM bytes: an
ordinary store moves about two DRAM bytes per logical byte, which is the point of the comparison.

## Grid (frozen)

- 64 MiB per thread per region; streaming cells move at least 4 GiB logical in whole passes;
  chase cells make 2^21 accesses per thread, divided evenly among K chains.
- Threads 1, 2, 4, 6, 8, 10, 12, 16, 20; kernels read, write, ntwrite, copy, ntcopy, memcpy,
  chase1, chase4, chase16, chase32; 7 rounds; seed 20261207.
- The machine as the queue leaves it (no pinning, governor, turbo or THP changes); `env.json`
  records CPU, kernel, THP mode, governor, turbo, load before and after, and the binary's SHA-256.

## Validity (frozen)

INVALID, with no reading, unless all of: the self-test passes; the roster is exactly the grid (every
kernel at every thread count in every round, once, nothing else, each with positive time and bytes);
and at the judged thread counts (8 and 10) every kernel's spread, slowest round over fastest round
in seconds per logical byte, is at most 1.25.

## Rule (frozen before any i9 data)

Statistics: per cell, the median logical GB/s over the 7 rounds. Ratios are paired by round:
the geometric mean of per-round ratios and its 95% t-interval (df = 6).

- **Q1, the streaming budget.** Read at 10 threads × 83.88 ms is the streaming byte budget. If it
  is below 3.0 GB, today's all-real traffic cannot fit the destination even as pure streaming reads,
  so the destination needs fewer bytes moved, not only more in flight.
- **Q2, write-allocate on output.** ntwrite/write at 10 threads. If its interval's lower bound
  exceeds 1.2, the output's write-allocate is a priced lever: the 838.8 MB output floor at each
  store kind's rate (`output_floor_ms`) is recorded as an opening for a delivery investigation.
  This run does not test any decoder delivery.
- **Q3, random against streaming.** chase32/read at 10 threads: the share of streaming bandwidth a
  deep random-line access pattern keeps.

Recorded, not judged: budgets for every kernel, each kernel's best thread count, and ntcopy/copy.

Predictions (frozen, scored but deciding nothing): read at 10 threads in [30, 38] GB/s; ntwrite
at least 1.4 × write; chase32/read in [0.3, 0.6].

## Budget and running

About 3–6 minutes on the i9 (a dry run of the whole grid on a 4-vCPU VM, whose 504 MiB L3 holds
the regions and so measures nothing, took 2 min 8 s end to end); the queue row declares `expect=20m`. One attempt; no repeat to chase a reading. Recipe `bench-i9-bandwidth-budget`
(`just submit bench-i9-bandwidth-budget`), one bundle with `runs.jsonl`, `env.json`,
`selftest.txt`, `report.txt`, `score.json`, `findings.tsv` and `outcome.txt`.
`python3 physical.py score DIR` rereads a bundle; `test_physical.py` tests the scorer on synthetic rows.

## Caveats

- Logical bandwidth, not IMC counters: the run cannot say how many DRAM bytes each kernel moved.
- 4 KiB pages unless the machine's THP mode gives huge pages; random-line chases pay TLB misses as
  the decoder would on the same machine. `env.json` records the mode.
- A machine calibration bounds what a decoder could reach; it is not a decoder measurement and
  no arm of it is a decoder result.
