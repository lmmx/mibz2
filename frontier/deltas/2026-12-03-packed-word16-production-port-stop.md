claim: packed-word16-production-port
by: claude-code
outcome: done
evidence: PR #2457 at 8c8d26e3abfd8f5c01835d7a3e0d59914d5eb5c7 (Benchmark run 47105337075); branch build/packed-word16-port at 49c4f95b40e9797457c1692515a92114209bc644

**What was asked:** does PackedWord16 (#2396's word length packed into the last byte of
the open kernel's 16-byte inline entry, removing the parallel `lens` array), ported
alone into the shipped decoder, pass PERFORMANCE-POLICY section 2 on its CI paired bench?

**What I found:** a scoped STOP under the rule frozen in the claim before data. The
port is exact: full release and debug suites, the arrow audit, the B5 tests and the
A6b redesign tests pass; all 431 Wikidata blocks are identical across libbzip2,
lbzip2 and every mibz2 route; same bytes in every bench cell. However, the CI bench
(10 paired rounds, AMD EPYC, 4 CPUs) finds no primary gain beyond noise. Wikidata
measures +0.2/-0.1/+0.1% at 1/2/4T. Text measures -0.5/-1.5/-3.2%, and the 4T
interval (-6.3%, +0.0%) still holds zero. There is no primary loss and no RSS change
of note. The kernel-level forced open-route diagnostic is neutral: Wikidata 1T 1.006
[0.999, 1.013], text 0.995 [0.982, 1.007]. A noisy local VM hint (0.856 vs 0.963) did
not reproduce. The `lens` array is about one byte per word, so it stays cache-resident
and its load was nearly free in the shipped emitters. #2396's gain came within its
cycle-tape speller (zero-spill leaf, dense anchors, two-tier chase), not from the
representation alone.

**What changed:** the claim card (done, STOP) and a dead-ends row. No production
source changes. #2457 is closed unmerged with its branch kept. A later push
(49c4f95) only relaxed a debug assertion that is compiled out in release; its
bench is not a second deciding draw.

**What's next:** do not re-port the representation alone. A production gain from
#2396 needs its emitter, and that is the walk-architecture question #2428 owns.

Utility: 2 — closes a plausible adoption path with exact evidence.
