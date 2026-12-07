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

## Attempt 1 (i9, 7 December 2026, pin ca992450): read kernel defective; stores, copies and chases stand

Bundle `i9-bandwidth-budget/run-20261207T015651Z.tar.gz` on `origin/evidence` at bb11160d, SHA-256
`d4fe8f23…4a3e` (verified against the receipt and the sidecar). i9-10900K, 96 s. The frozen scorer
said VALID: roster complete, self-test passed, every judged spread ≤ 1.205.

**The read row is an instrument defect, not a machine property.** It reports 1,285 GB/s at one thread
from 64 MiB (three times the L3). The shipped binary's disassembly shows `k_read` called once per cell
and the pass loop left only counting: `k_read` is pure over memory that the loop never writes, so GCC
hoisted it. Dividing the row by its passes gives 18.9–35.6 GB/s, one real pass at each thread count.
That quotient is a diagnostic reading, not a frozen result. **Q1 and Q3 (which use read) are void for
this attempt.** Every other kernel calls into memory with side effects or a barrier on each pass, and
its numbers are physically plausible; they stand under the frozen rule:

- **Q2: ntwrite/write at 10 threads = 2.341 [2.336, 2.345]**, above the 1.2 lever bar. Ordinary stores
  saturate at 16–19 GB/s logical from two threads on; non-temporal stores reach 37.7 GB/s. Writing the
  838.8 MB output once at the whole machine's 10-thread rate costs **52.1 ms with ordinary stores
  against 22.3 ms with non-temporal stores**, out of the 83.88 ms destination. Copying it (read +
  write) costs 78.2 ms (ordinary), 51.4 ms (non-temporal) and 51.7 ms (glibc memcpy, which already
  streams at this size).
- Random 64-byte lines: 22.9 GB/s at 10 threads with 32 chains (14.3 GB/s at 10T with 4 chains, 7.1
  with 1); about 24 GB/s at 20 threads. One chain costs 81 ns a line at one thread.

## Amendment 1 (frozen before attempt 2's data)

- `bw.c`: a compiler barrier after each `k_read` pass keeps every pass (checked in the disassembly).
  The sum replaces the XOR fold so equal passes no longer cancel. Nothing else changes: same grid,
  seed, sizes, kernels and order.
- Validity adds: no cell's maximum may exceed 50 GB/s (dual-channel DDR4-2666 peaks at 42.7 GB/s).
  Re-scored under this rule, attempt 1 is INVALID, as it should be.
- Attempt 2 is the same recipe at the repaired pin. Its Q1 and Q3 are the frozen readings; its Q2 is
  reported beside attempt 1's, not substituted for it. No further repeat.

## Attempt 2 (i9, 7 December 2026, pin 265715af): VALID

Bundle `i9-bandwidth-budget/run-20261207T025937Z.tar.gz` on `origin/evidence` at e86a167b, SHA-256
`ed78f64b…b36c` (receipt and sidecar match; `report.txt` reproduced byte for byte; the binary calls
`k_read` on every pass). Every judged spread is at most 1.239, and no cell exceeds the DRAM peak.

- **Q1: read at 10 threads is 32.95 GB/s, so 2.76 GB per decode at 83.88 ms.** That is below the
  all-real decode's ~3.0 GB. Even if every byte of today's traffic streamed at the machine's best
  sustained rate, the destination would not fit. It needs fewer bytes moved, not only more in flight.
  The read rate peaks at 35.8 GB/s at 4 threads and falls slowly to 30.9 at 20.
- **Q2 replicates: ntwrite/write 2.341 [2.317, 2.364].** The 838.8 MB output costs 52.0 ms at the
  ordinary-store rate and 22.3 ms with non-temporal stores, at the whole machine's 10-thread rate.
- **Q3: chase32/read is 0.666 [0.615, 0.722].** Deep random-line access keeps two thirds of streaming
  bandwidth (22.8 GB/s), more than the programme's "about half" guess, but only with many independent
  misses in flight: 4 chains per thread reach 13.8 GB/s, one chain 7.1.

Predictions: read in band (yes), ntwrite at least 1.4x write (yes), chase32/read in [0.3, 0.6] (no,
0.666: random access is cheaper than predicted when it is deep).

What the budget says, as arithmetic on these medians and no more: at 10 threads, 83.88 ms buys about
2.76 GB of streaming reads, 1.35 GB of ordinary-store writes or 3.16 GB of non-temporal writes. The
output alone, written with ordinary stores, takes 52 ms of it. A decoder at the destination must
write its output without write-allocate (or from cache with no DRAM read-for-ownership), and keep its
remaining traffic near 1–1.5 GB.
