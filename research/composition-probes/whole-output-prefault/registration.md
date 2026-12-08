# Registration: whole-output-prefault (frozen before any measured comparison)

Claim: `decoder-composition--whole-output-prefault` (mechanism `decode-parallel-output-assembly`).
Code pin: master 8bb59f60 plus this directory as committed with this file.

## Question

`decode_parallel` (and therefore Python `mibz2.decompress` at threads > 1) assembles its
whole output by `extend_from_slice` on the reader thread into fresh pages, so each output
page costs a first-touch fault and a kernel zero fill on that one thread, serially
(#2752, `research/composition-probes/output-write-allocate/`, follow-up 2). Is that append on
the critical path, and does a helper thread that first-touches the output ahead of the
append cut whole-call wall without raising CPU or peak RSS beyond a frozen bound?

## Exploration before freezing (not evidence)

One in-process screen and one 3-round fresh-process screen on this VM (wikidata x4, 4
threads) chose the arm shape: a0 ≈ 850-940 ms, drain-only ≈ 650-760 ms, prefault with
exact sizing ≈ 760-820 ms, epoch-sized prefault with 8 MiB pieces, lookahead 2 ≈ 830-850 ms;
32 MiB pieces raised VmHWM by ≈ 110 MiB and were not faster. Those rows are discarded.

## Arms (src/main.rs; one arm, one round per fresh process)

- **a0** (control): `mibz2::decode_parallel(data, threads)` as shipped.
- **p8x2** (candidate): the same decoder, feeder and block loop; the output is reserved in
  epochs of spare capacity (first `max(8 × input, 16 MiB)`, then doubling the total;
  glibc grows it by mremap). Within an epoch a helper thread writes one byte per 4 KiB page
  of the spare capacity in 8 MiB pieces, at most 2 pieces ahead of the reader, and hands each
  piece over a bounded channel; the reader copies blocks into the pieces
  (`MaybeUninit::write_copy_of_slice`), then `set_len` (the one `unsafe` line), then
  `shrink_to_fit`. Spent block buffers go back to the decoder as in a0.
- **o8x2** (diagnostic only): p8x2 with the exact output length reserved in one epoch.
- **d** (diagnostic only): drain; block lengths summed, nothing kept.

## Contract

Exact output: every a0/p8x2/o8x2 run's length and CRC-32 (mibz2 kernel) equal the pinned
values below; d's summed length equals the pinned length. Any mismatch makes the whole
comparison VOID. Measures per run: wall of the call (Instant), process CPU
(utime+stime from /proc/self/stat over the call, 10 ms ticks), VmHWM of the process.

| corpus | reps | threads | rounds | len | crc |
|---|---:|---:|---:|---:|---:|
| corpora/wikidata.bz2 (SHA-256 82f65ace…9915) | 4 | 4 | 15 (primary) | 838800784 | 2219482865 |
| corpora/wikidata.bz2 | 4 | 2 | 10 (guard) | 838800784 | 2219482865 |
| text.bz2 (gen-corpora.sh; SHA-256 b8e4b956…d3a7) | 4 | 4 | 10 (guard) | 268435456 | 3230260579 |
| random.bz2 (gen-corpora.sh; SHA-256 45f9ca61…fb7c) | 2 | 4 | 10 (guard) | 67108864 | 3124625022 |

Primary: arms a0,p8x2,o8x2,d; guards: a0,p8x2. Order rotated by round (run.sh).

## Decision rule

Per round, paired ratio r = p8x2 / a0 (wall; likewise CPU and VmHWM difference).

- **ROOM** if, on the primary, median r ≤ 0.95 and r < 1 in at least 11 of 15 rounds, and
  every guard holds: primary median CPU ratio ≤ 1.05; primary median VmHWM excess
  ≤ 48 MiB; each guard corpus median wall r ≤ 1.02.
- **HURTS** if primary median r ≥ 1.02, or ROOM's wall test passes but a guard fails.
- **FLAT** otherwise.

ROOM is VM evidence only. It earns a production claim (src/lib.rs `decode_parallel`, new
`unsafe` under B5, and an i9 comparison of `decode_parallel` wall); it adopts nothing.

## Budget

45 minutes of VM measurement for this registration; one distinct rescue at most, registered
before its data. Environment: 4-vCPU Xeon @ 2.10 GHz VM, 260 MiB L3, Linux 6.18.44, THP
`madvise`, glibc 2.39, rustc 1.99.1.
