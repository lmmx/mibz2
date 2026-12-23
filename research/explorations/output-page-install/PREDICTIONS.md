# Predictions, frozen before any decoder arm was timed (23 December 2026)

Seen beforehand: only the synthetic fill in `fill.c` (no decoder), on this 4-vCPU VM. With 4 KiB
faults: plain stores 414 ms at 1 thread and 220 ms at 4; tile then `UFFDIO_COPY` 227 and 153 ms;
already present pages 98 and 50 ms (medians of 5, 838.9 MB).

Arms, one binary, fresh process per call, Wikidata x4 and 1,200 distinct blocks:

| arm | contract |
|---|---|
| P | shipped 0.5.35: retained tape, spell into the fresh output, CRC each 32 KiB |
| T | spell into a page-congruent recycled tile, CRC there, ordinary copy to the output |
| U | T, but whole pages are installed with `UFFDIO_COPY` (no zero-fill, no fault, one store) |
| S | no retained tape, dictionary edit or second CRC: planning settles into its own buffer, then an ordinary copy |
| SU | S, but whole pages installed as in U |

Predicted call time over P, VM, 4 KiB faults, direct route forced at 4 workers:

| arm | x4 | distinct |
|---|---|---|
| T | 1.03 (0.99-1.08) | 1.03 (0.99-1.08) |
| U | 0.92 (0.86-0.98) | 0.94 (0.88-0.99) |
| S | 1.02 (0.96-1.08) | 1.02 (0.96-1.08) |
| SU | 0.94 (0.87-1.01) | 0.95 (0.88-1.02) |

The i9 (10 threads, Linux 6.8): U 0.97 (0.94-1.01). Batching the faults saved only 33-46 ms of
CPU a call there and user time then rose; U keeps that saving and should also remove part of the
35 ms of cold user stores, but it still pays the kernel for every page's allocation and charge.

VM screen rule: an arm goes to the i9 only if its paired interval lies wholly below 0.97 on both
corpora. A VM result decides nothing else: two earlier page-supply arms gained 6-7% here and
nothing on the i9. S and SU are also reported against each other and T, to price the tape.
