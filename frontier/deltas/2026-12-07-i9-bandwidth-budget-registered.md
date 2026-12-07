claim: decoder-composition--i9-bandwidth-budget
by: claude-code
outcome: partial
evidence: research/composition-probes/i9-bandwidth-budget/README.md (grid, validity and rule frozen before any i9 data); bw.c SELFTEST PASS; test_physical.py (7 scorer tests); whole-grid VM dry run 2 min 8 s, numbers void by design (504 MiB L3 holds every region)

**What was asked:** decoder-composition lead 7's fourth strand: replace the estimated 1.8–2.9 GB byte budget for 83.88 ms with the i9's measured sustainable bandwidth, for streaming reads, ordinary stores, non-temporal stores, copies and random-line reads.
**What I found:** nothing timed yet, by design. Prior i9 figures are a four-core sequential read (33.5 GB/s, October) and a decoder-mix IMC ceiling (about 33 GB/s); neither separates write-allocate from non-temporal stores or measures random-line throughput by in-flight depth.
**What changed:** a self-contained C probe (SSE2, unpinned threads, one process for the whole grid, seeded per-round order, built-in self-test), its scorer and tests, and recipe `bench-i9-bandwidth-budget`. Nothing under src/ changes. Rule: Q1 streaming budget (read at 10T × 83.88 ms against today's ~3.0 GB), Q2 ntwrite/write at 10T (lever if the paired interval's lower bound exceeds 1.2; the 838.8 MB output floor per store kind is recorded), Q3 chase32/read at 10T.
**What's next:** queue row on master, ready tag at this branch's head once CI is green, read the bundle with the frozen scorer, record findings.tsv and the budget in the decoder-composition brief.
**Caveats:** logical bytes, not IMC counters; a machine calibration, not a decoder result.
