# Predictions the replay makes about a run it does not own

Frozen 26 December 2026, before any i9 count of this source exists. `bench-ten-worker-memory-traffic-i9` (A2, #4104) will
read the memory controller for `base` = `a60552acc`, whose decoder is the source replayed here, on x4 at 10 and 8 threads.
Nothing is asked of that run. If these miss, every displacement price in this folder is withdrawn.

Lines a block from `data/replay-1.txt` and `data/replay-3.txt` (LRU to random victim), times 932 blocks and 64 bytes. Reads add
1.05 KiB an output page (observed), and one or two passes over 47 MB of input. The upper ends allow the fifth by which the
same model was low at 0.5.35.

| quantity, x4 | predicted | range |
|---|--:|--:|
| R1 `base`, 10 threads, reads | 1.12 GB | 0.93 to 1.45 |
| R2 `base`, 10 threads, writes | 1.58 GB | 1.45 to 1.95 |
| R3 `base`, both | 2.70 GB | 2.40 to 3.30 |
| R4 reads at 10 workers less reads at 8 | +0.25 GB | +0.15 to +0.38 |
| R5 both at 10 workers less both at 8 | +0.47 GB | +0.30 to +0.75 |

R4 is the one that matters: it says ten workers sit on a cliff that eight mostly do not. It is void if the 8-thread call does
not take the direct route (`whole_output_workers_here` asks for as many threads as cores).

| workers | 4 | 6 | 8 | 10 |
|---|--:|--:|--:|--:|
| scratch refetched, lines a block, LRU | 1,184 | 2,601 | 6,164 | 11,239 |
| the same, random victim | not run | not run | 11,995 | 15,172 |
| floor, output never cached, LRU | 71 | 396 | 842 | 1,833 |
