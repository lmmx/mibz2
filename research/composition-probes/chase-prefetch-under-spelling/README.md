# The chase hidden under the previous block's spelling: exact, and slower at the i9's latencies. STOP

Investigation `decoder-composition--chase-prefetch-under-spelling`. Research only: no `src/`, queue or release change.
Question, rule and predictions were frozen in [PREDICTIONS.md](PREDICTIONS.md) before any timing. Timings are from a
4-vCPU VM with a 2 MiB L2 and no hardware counters.

**Result.** While the chase of one block waits for its links, the worker can spell the block before it. Stepping 12 to
32 lanes by one hop, prefetching their next links and then spelling as many codes gives the same tapes and the same
bytes. It pays only when a hop is very slow. With links where they naturally lie it takes **1.14 to 1.20** of the time of the
shipped shape at its best lane count; with every link pushed out of L2, 0.77 to 0.79. The rule needed both at most 1.02 and
at most 0.90.

## Timings

Chase of block k+1 plus spelling of block k, over the shipped shape (twelve lanes in registers, then spelling). Median of
45 rounds, arms in a new random order for every pair of blocks. 47 Open blocks of Wikidata x1 and 29 of the
distinct chunk c00, captured from the production decoder.

| links | corpus, build | 12 lanes | 16 | 24 | 32 | shipped against itself |
|---|---|--:|--:|--:|--:|--:|
| natural | x1, default | 1.208 | 1.203 | 1.247 | 1.320 | 0.985 |
| | x1, aligned | 1.222 | 1.178 | 1.239 | 1.287 | 0.999 |
| | c00, default | 1.188 | 1.172 | 1.179 | 1.264 | 1.001 |
| | c00, aligned | 1.191 | 1.140 | 1.190 | 1.230 | 1.015 |
| one a cache line | x1, default | 0.922 | 0.850 | 0.778 | 0.767 | 0.987 |
| | x1, aligned | 0.927 | 0.841 | 0.788 | 0.782 | 0.993 |
| | c00, default | 0.944 | 0.857 | 0.793 | 0.795 | 0.988 |
| | c00, aligned | 0.927 | 0.851 | 0.791 | 0.791 | 0.995 |

## Where the i9 sits

Lane state in memory, a prefetch a hop and leaving the spelling loop every few codes cost 0.4 to 0.7 ns a hop on this VM
before anything is hidden. On x1, spreading the links adds 9.0 ns a hop to the shipped shape and 5.7 to the 24-lane one, so on
a straight line between the two placements the 24-lane arm breaks even once a hop costs about **1.9 ns** more than it does
here. The i9's whole chase, waits included, is about **0.98 ns** a hop (152.3 ms of CPU less the 4.8 ms of wall that twelve
lanes saved, over 106.27 M hops). There is not enough waiting left to buy the switch. That is an interpolation, not an i9
measurement.

This also bounds plain wider chases that keep lane state in memory: they save a part of the same 0.98 ns.

## Predictions

| | predicted | measured (best lane count) |
|---|---|---|
| natural placement | 1.15 (1.02 to 1.35) | 1.14 to 1.20: held |
| spread placement | 0.88 (0.70 to 1.05) | 0.77 to 0.79: held |
| best lane count when spread | 24 | 24 and 32 tie |

## Caveats

- The first runs (`results/rotated-order/`) rotated the arms, so each always followed the same one, and two copies of the
  control differed by up to 20%. They are kept and not used. Random order brought the copies within 1.5%.
- The plan was 40 blocks a corpus. The capture's stride gave 47 and 29.
- The probe lays each segment's tape out flat instead of in linked pages, in every arm. It reads trusted captures and
  checks no input.
- `big-leaps` L14 fused MTF into the chase and lost for a different reason, a partner too heavy to share the window.

## Reproduce

Apply `capture.patch`, build `--example cap`, and run it with `CAP_EVERY=5 CAP_DIR=DIR` on `corpora/wikidata.bz2` (12 for
c00's whole blocks, made with `examples/windows` from `origin/bench-data:prefix/wikidata-20261214/c00.bin`). Then
`cargo run --release -- DIR 45` in `probe/`.
