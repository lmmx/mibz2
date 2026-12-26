# Fresh output is part of the algorithm: what is paid more than once?

Investigation `decoder-composition--fresh-output-pay-once`, opened 26 December 2026 from master `29ce1ebc`
(decoder source identical to `a60552acc`: v0.5.38 plus #4027). Discovery only: no pull request, no CI request, no
i9 run and no change to `src/` or master. Work is on `origin/claude/loving-goodall-dg1hv3`.

## Question

`decode_parallel` returns a fresh contiguous `Vec<u8>`. Every byte of it is, today, allocated by the kernel, zeroed,
faulted in, stored, read back for its CRC, held in the shared cache after its last use, and handed over in stream
order. How much of that can be paid once, by changing how spelling, RLE1, CRC, placement, page ownership and the
order in which blocks finish relate to each other?

## Fixed contract

Same public API, output bytes, error kind, block and bit. A fresh output in every call. Not allowed: a reused, lent or
pre-touched output, cost moved to the caller or outside the timer, weaker integrity checks, PGO, a GPU, dispatch on a
CPU's identity. Target: Wikidata x4 (838,800,784 bytes, SHA-256 of input `0b820d14...`), ten unrestricted workers,
i9-10900K. Reference 125.77 ms (v0.5.38); goal 83.88 ms.

## Evidence rules

1. **Physical** facts come only from i9 bundles on `origin/evidence`, each with its pin. A fact measured on an older
   decoder carries a transfer label: `transfers` (a property of machine and kernel), `rescale` (needs current counts) or
   `unknown`.
2. **Counts** on current source (instructions, lines, pages, system calls, simulated misses) may come from this VM.
3. **VM wall times are never evidence** of an i9 effect.
4. A price nobody measured is written `unknown`, with the range the arithmetic allows.
5. Every candidate is charged for construction, ordering, guards, memory footprint and added work, and names the
   closed routes nearest to it and the premise that makes it new.
6. A prototype is built only for a candidate that survived a check by someone who did not propose it.

## Not ours

A2, the separate page tape (#4104). CRC over long words (#4101, #4105). Launch and admission work, sparse band
recovery (#4100). Laying one buffer over the dead stages of another (#3936, arms O1 to O4). Caller-owned output (#3899).
