## Address-space controls

The original 640 and 768 MiB parallel probes exhausted address space on
the release itself. Preserve those failures including the exit values.
Do not score timings from these controls. Add a separate positive control
at 2 and 4 requests, 768 MiB virtual, two glibc arenas for both processes
(MALLOC_ARENA_MAX=2). This bounds unrelated per-thread virtual arenas
without turning off large mmaps or limiting the number of threads.
Use identical x1 and half/full/half sequences, both layouts. Expect all
to fit. Also exercise a large-to-small turn (wiki, text, r255, wiki)
at 288 MiB sequential and 768 MiB at four. Demand all checksums and no
new failure against the corresponding release. The arena setting is
diagnostic only and earns no speed claim.
