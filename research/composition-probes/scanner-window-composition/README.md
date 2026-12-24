# The scanner's window and the whole-block pool: which gain is left where

Investigation: `decoder-composition--scanner-window-composition`. It composes #4025 at ebd1b8af (the
scanner reads its input in place) with #3923 at 51ec555a (a pool of whole blocks with no scanner).

## From the code

The two are alternatives, not a stack. A call takes the pool or the scanner. The pool has its own
feeder, which already cuts the input into segments with one copy at each cut, and never builds
`ChannelSource`. It shares only `Scanner`, whose lookahead #4025 also changes, and it asks that for a
block's symbols only when no worker holds the block. That happened to no block of Wikidata x4, the
3,532 distinct blocks, text, random, records or `pattern` (the pool's own count, `repaired: 0`).

So the window should save nothing on a pool call for those inputs. The merge is textually clean in
`src/`, and the pool's 32 tests pass on it.

## Exploratory 2x2, 4-CPU VM

`paired.py`: one decode of the Wikidata x4 file a process, blocks lent, arms rotated; 20 rounds at
4 threads and 12 at 3. Ratios of wall time, geometric mean [95% t interval]; rows in `vm/`.

| | 4 threads | 3 threads |
|---|---|---|
| window on the scanner | 0.952 [0.928, 0.978] | 0.981 [0.945, 1.019] |
| pool on the base | 0.848 [0.822, 0.874] | 0.595 [0.561, 0.632] |
| window on the pool | 1.012 [0.988, 1.036] | 0.957 [0.902, 1.015] |
| both, against neither | 0.857 [0.837, 0.878] | 0.570 [0.550, 0.590] |
| interaction (1: the ratios multiply) | 1.062 [1.017, 1.109] | 0.975 [0.903, 1.054] |

At 4 threads the gains do not multiply: with the pool, the window's gain is gone. At 3 threads
nothing about the window is resolved.

The 4-thread scanner gain was not seen in #4025's own VM timing (0.995 [0.979, 1.038]). That run
used an earlier build, copied the output into a buffer and decoded several times a process. I have
not separated these causes, and neither number predicts the i9.

## i9 measurements

**Outcome, 24 December 2026.** `bench-stream-pool-gate-i9` returned `NONE` (#4036): no placement is
admitted, so there is no eligible composition and run 2 below is not registered. Text took 1.07 to
1.24 of the stream decoder's time at 8, 10 and 20 threads. The current scanner is the only case for
#4025. If a later pool is admitted, run 2 applies to it with its own rule.

1. **The current scanner:** `bench-scanner-input-window-i9`, registered in #4025. It alone
   decides whether #4025 is adopted.
2. **Compositions:** the 2x2 above on the i9, once `bench-stream-pool-gate-i9` names the placements it
   admits and their cap C. The arms are serial, serial with the window, the pool at the admitted C,
   and that pool with the window. Placements: each admitted one, and 10 unrestricted threads even if
   it is refused. Inputs: Wikidata x4, the distinct blocks and text. 12 rounds, about 15 minutes.
   Its recipe and rule are frozen after the gate's result, before any data of its own, because the
   gate decides which compositions are eligible.
   - Predictions: window on the pool 0.99 to 1.01 on every input; window on the scanner as in 1.
   - What it decides: if the pool is admitted at a placement, #4025's gain is claimed there only to the
     extent that this run shows one. Where the pool is refused, #4025's gain stands by itself. A loss
     beyond noise on the pool arms would keep the pool on the old lookahead.

If #3923's dispatch lands first, `BzReader::parallel` may itself take the pool. The serial arms must
then be `parallel_with(open, threads, 4 * threads, Kernels::detect())`, which stays on the scanner.
Its author's draft keeps the scanner on machines with fewer than eight shared physical cores, under a
CPU quota, and wherever the gate refuses the pool. There the window still applies.
