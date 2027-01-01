# Does limiting parallel blocks recover #4233's loss on the generated pattern file?

1 January 2027. Started 12:37 UTC; reassess at 13:37, stop by 14:07 (the research journal's 60/90-minute rule).

**Question.** #4233 lost its i9 run on one cell: `pattern-gen` at 10 threads, 9.4% slower. The proposed explanation is that extra busy cores overload shared cache or memory, so that limiting how many such blocks are decoded at once would recover the loss. This is a new inquiry. #4233's LOSS and forecast stand.

**Already measured, i9, 0.5.42** (`bench/competitors/2026-12-31-stream-*-0.5.42`, medians of 5, streaming, the 19.6 MB generated pattern file):

| threads | 1 | 2 | 4 | 6 | 8 | 10 |
|---|---|---|---|---|---|---|
| pattern wall, ms | 20.9 | 14.7 | 13.9 | 14.1 | 14.3 | 14.9 |
| pattern CPU, ms | 21.8 | 28.3 | 39.4 | 62.0 | 72.6 | 73.7 |
| Wikidata CPU, ms | 209.9 | 224.2 | 234.2 | 237.8 | 235.4 | 233.8 |

Throughput is flat from 2 threads and CPU time more than triples. That shows saturation, not its cause.

**Prior work.** `fallback-walk-footprint` (blocked) found the same shape on `text` in November. It proposed a limit of six concurrent fallback walks and never built it. Its two i9 diagnostics returned NOT-L3 (L3-miss stalls explained 11% of the added CPU) and IN-CORE, the latter with a counter that missed prefetches. So "shared cache" is not settled there either.

## Test, written before any of its measurements

Three causes predict different things on a 4-core VM:

1. **Shared cache or memory.** One decoder on its own core slows when other cores only touch memory, and not when they only spin.
2. **Kernel work** (page faults, unmapping, address-space locks). The added CPU is system time, and it follows faults. Separate processes do not share an address space, so four separate one-thread decoders inflate much less than one four-thread decoder.
3. **Hand-off between threads** (sleeping and waking). Context switches rise; neither aggressors nor separate processes inflate.

Arms, one decoder at 1 thread pinned to CPU 0, the other three CPUs idle, spinning (`spin`), each walking its own 8 MiB at random (`cap`), or each writing a 64 MiB buffer in order (`write`); then four one-thread decoders together (`copies`), and one decoder at 4 threads (`t4`). User and system CPU, faults and context switches from `wait4`. Twelve interleaved rounds; `pattern-gen`, `text`, `random`, `wikidata`; 0.5.42's build.

**Rule.** Cause 1 holds on the VM if `cap` or `write` raises `pattern-gen`'s user CPU at least 1.20x over `spin` in at least 10 of 12 rounds, and at least half of `t4`'s added CPU over 1 thread is user time. If `t4`'s added CPU is mostly system time, cause 2 holds and a limit on blocks is not the remedy to build first: the allocation is. Otherwise the explanation is not supported here: record a STOP for the limit, unless an i9 measurement already on file decides it.
