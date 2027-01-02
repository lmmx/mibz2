# i9 readback: long runs checked from their list, against 0.5.42

- `verdict.json`: `i9/score.py` at 9ef35679 on `bench-safe-runs-i9/20270101T190336Z-9ef35679f15a-batch-0001.tar.gz` on the `evidence`
  branch (sha256 002231d6ddae6209381705057bcb2113b403e8dbf9ebc484c0e50de3148f802c). **Verdict: PASS.** Both batches completed.

Streaming wall time over 0.5.42's, 48 paired rounds in each of two code layouts, pooled, with 95% intervals.

| file | 1 thread | 4 threads | 10 threads | peak memory, 1 thread |
|---|---|---|---|---|
| one byte | 0.359 [0.355, 0.363] | 0.400 [0.395, 0.404] | 0.408 [0.405, 0.411] | 29.4 to 11.2 MiB |
| random-length runs | 0.623 [0.620, 0.627] | 0.592 [0.586, 0.598] | 0.599 [0.592, 0.606] | 19.1 to 10.2 MiB |
| runs to 4,096 bytes | 0.521 [0.518, 0.523] | 0.660 [0.651, 0.669] | 0.661 [0.654, 0.667] | 18.3 to 9.2 MiB |
| wikidata | 1.003 [0.995, 1.010] | 0.999 [0.989, 1.009] | 0.999 [0.980, 1.019] | 16.7 to 16.7 MiB |
| text | 0.997 [0.984, 1.010] | 1.000 [0.993, 1.007] | 1.004 [0.996, 1.012] | 17.3 to 17.5 MiB |
| runs of 50 to 76 bytes | 0.997 [0.989, 1.006] | 0.996 [0.985, 1.008] | 0.997 [0.984, 1.010] | 26.2 to 26.4 MiB |
| pattern | 0.998 [0.993, 1.004] | 1.000 [0.988, 1.012] | 1.001 [0.986, 1.015] | 12.2 to 12.3 MiB |
| pattern-gen | 0.996 [0.982, 1.011] | 1.003 [0.987, 1.018] | 1.006 [1.001, 1.012] | 12.2 to 12.3 MiB |
| records | 1.010 [1.000, 1.019] | 1.008 [0.994, 1.021] | 1.009 [1.004, 1.015] | 15.3 to 15.5 MiB |
| random | 1.010 [1.003, 1.018] | 1.009 [1.005, 1.013] | 1.004 [0.994, 1.014] | 14.5 to 14.7 MiB |

**Costs inside the limits.** `random` is 1.0% slower at 1 thread and 0.9% at 4, and `records` 1.0% at 1 thread and 0.9% at 10, each just beyond
noise; `pattern-gen` at 10 threads is 0.6%. In one of the two layouts `text` at 10 threads is 0.9% slower beyond noise; pooled it is level.
The rule allows other files 5%.

**Not covered.** `decode` and `decode_parallel` were not timed on the i9. The candidate contains #4248 and 0.5.42 does not. The gain is smaller on
smaller files of the same kinds (VM, in the parent README).

**Instructions, VM.** Callgrind on Wikidata at one thread: 2,788,376,004 against 2,788,091,426 for 0.5.42, +0.010%.

**The 1% on random and records.** CI's benchmark at 44585486 (10 rounds, Xeon 6975P-C, base efe9632f) shows it too: `random` +1.8% at 1 thread, `records` +0.8% and
+1.8% at 1 and 2, and `text` +1.2% at 1, which was level on the i9. Callgrind at one thread gives 826,092,738 instructions against 826,080,976 on `random`, 1,111,302,942 against
1,111,288,387 on `records` and 399,023,346 against 398,921,729 on `text` (+0.001%, +0.001%, +0.025%), and the eight heaviest source files execute equal counts. So it is not
added work. Where the compiler places the unchanged loops is the likely cause, which has not been tested.

**Against other decoders.** In the 0.5.42 competitor comparison, on the same files and the same kind of processor, pbz2 was ahead of mibz2 on these two files up to 10 threads.
Its medians there were 8.7, 9.4 and 9.5 ms on one byte and 6.4, 6.1 and 6.7 ms on runs, at 1, 4 and 10 threads. The candidate's medians here are 4.0, 5.6 to 5.7 and 5.8 to 5.9 ms,
and 4.3 to 4.4, 6.1 to 6.2 and 6.2 ms. Those are two separate runs with different harnesses, so this suggests the one-byte deficit is gone and the
runs deficit is gone at 1 thread and about level at 4. Only a new competitor comparison can settle it.
