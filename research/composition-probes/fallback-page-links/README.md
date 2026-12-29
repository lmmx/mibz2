# Fallback inversion at fixed worker counts

**The dense text problem stays open.** Two 20-bit links per five bytes cut table storage by about 35%. Packing them cost more than the walk saved. On long periodic runs an exact path copy instead removed almost the entire table walk. At ten explicit workers the pattern's median CPU dropped from 1.70 to 0.19 seconds in this VM, with identical output. The guard never fired on journal text, source, random, either set of English Wikipedia articles or Wikidata. It cannot earn primary acceptance.

This is the record of `decoder-composition--fallback-page-links` on release source 371555799c7d587f57388020af37941104d6e313. [Frozen plan](PLAN.md), [charged ceiling](CEILING.md), [algorithms and proofs](NOTES.md), [rows and compiled-code checks](results/), [offline scoring](report.py). All binaries were built in disposable trees, with the ordinary front, dispatch policy, RLE1, CRC and delivery. No production change, gate change or new unsafe block.

## What the physical evidence licenses

The verified [#3923](https://github.com/lmmx/mibz2/pull/3923) first run, SHA-256 `382965fa50a1d172f4682f17337feb885ad9fec5cef5127ccf0c60998fae5090`, has 12 observations per cell. Medians recomputed from rows, in ms, use the midpoint of the two middle values.

| pool input | pinned six CPU | unrestricted ten CPU | pinned six wall | unrestricted ten wall |
|---|---:|---:|---:|---:|
| journal text ×8 | 300 | 660 | 61.36 | 77.29 |
| 251-byte pattern | 395 | 910 | 70.48 | 97.60 |

Thread count and placement both changed. The roughly 2.2× CPU increase motivates reducing work within each block. It does not establish a miss rate. The November [demand](../../../docs/journal/2026-11-30-text-walk-l3/verdict.md) and [snoop](../../../docs/journal/2026-11-30-text-walk-snoop/verdict.md) experiments leave prefetched traffic and latency unresolved. The [cost map](../../cost-map/plan.py) prices both large dense tables in the same hop bin. The model's spill penalty also remains for ten large tables. Even the simulated benefit depends on spatial prefetch assumptions. No PMU or hardware savings are inferred here.

## Paid dense screen

The production baseline expands the front's byte/length records into 32-bit LF links with the byte in the low eight bits. It walks 32 lanes, prefetching successors, then assembles reversed segments. The new table folds only addresses, preserving the emitted byte with a small index into F. High reserved addresses stand for segment terminals. See [paired.rs](paired.rs). The walk always emits and joins the output. The constructor must pay for padding, initialization, metadata and every record.

| variant | principal change | text C+E | e C+E | text / e table cut |
|---|---|---:|---:|---:|
| paired | three speculative links | 1.730 | 2.040 | 35.3% / 34.9% |
| six | six links using a wide multiply | 1.620 | 1.547 | 35.3% / 34.9% |
| cursor | packed increments and nibble addresses | 1.837 | 1.770 | 33.1% / 32.0% |
| staged | expansion in 8.5 KiB, then regular packing | 1.457 | 1.414 | 35.1% / 34.6% |

Five fresh process pairs per input. C+E is the paired geometric ratio of the complete fill and walk times, including segment assembly. The threshold was 1.25. Table cuts sum table and auxiliary bytes across eligible blocks, relative to 4n. They describe representation size, not total resident memory or traffic. The last text interval is wide, [0.936, 2.268]. On e even its lower end exceeds the threshold. The first paired version cost 1.363× and 1.490× the streaming wall time on text and e in the serial reader, and 1.613× and 1.464× at four.

The unchanged staged code also missed the alternative streaming test. Explicit six-worker ratios were 1.126 on text and 1.272 on e. At ten workers they were 1.164 [0.865, 1.566] and 1.172 [1.065, 1.289]. Median ten-worker CPU rose from 1485 to 1810 ms and 2570 to 3015 ms respectively. Neither input met 0.95. This stops the paired-nibble construction under this screen.

The accounting check refused a first stage comparison that included an 86-row Wikipedia remainder on one side. Its [incomplete record](results/paired-clock-wiki-incomplete.tsv) stands. The stage rows compare identical sequences of (n, records, primary) above the gate, with 56 text blocks and 107 e blocks. Whole calls include all blocks, even those ineligible or routed elsewhere. The cursor's first arithmetic version failed the standalone differential test. Its corrected version passed before timing. Both incidents are detailed in the ceiling log.

## Exact path copy on periodic inputs

[The sparse route](laps.rs) tries a bounded walk only on trusted runs with fewer than n/64 records. A repeated band identifies a previous word. A minimum over every band in that word proves the exact number of translated copies. It also works with a nonzero translation and a last partial word. A failed attempt runs the ordinary inversion, including when a malformed column does not return to the primary row after n steps.

The ordinary-table [witness](results/witness.tsv) checks the predicted positions and letters. It leaves 44,427 single steps over 100,400,000 rows. A full pattern block needs at most 7,280 × 16 + 4,096 × 8 = 149,248 bytes of band and history allocations, versus 3,599,924 bytes for the ordinary table alone. Output and retained allocations still count in process RSS. The separate [route check](results/routes.txt) reports 112/112 and 88/88 successful blocks on the two patterns.

| input | reader | wall ratio [95% paired interval] | CPU ms, base → copy | peak MiB, base → copy |
|---|---|---:|---:|---:|
| pattern | serial | 0.286 [0.201, 0.407] | 405 → 100 | 106 → 99 |
| pattern | request 4 | 0.421 [0.248, 0.714] | 970 → 195 | 136 → 113 |
| held phase | serial | 0.250 [0.222, 0.282] | 210 → 50 | 57 → 52 |
| held phase | request 4 | 0.549 [0.414, 0.727] | 465 → 90 | 78 → 62 |
| pattern | explicit 6 | 0.401 [0.320, 0.502] | 1370 → 210 | 158 → 115 |
| pattern | explicit 10 | 0.238 [0.160, 0.355] | 1700 → 190 | 187 → 117 |
| pattern | request 10 | 0.352 [0.156, 0.796] | 2535 → 300 | 187 → 117 |

Across all five panels, the callers compared 55,564,970,616 output bytes in 642 fresh processes. CPU and peak RSS are medians. Times include reader construction, a fresh reserved output, the complete read, and reader drop. An untimed comparison demands every byte. CPU ticks are 10 ms. Every cell uses a fresh process for each arm, including a second invocation of the identical baseline as A/A. Orders are shuffled and reversed, with six rounds for training and ten for held controls. Intervals are two-sided Student intervals on paired log wall ratios.

The machine is a shared Xeon Platinum 8573C VM, five logical CPUs, four CPU quota, reported 260 MiB L3. The pressure reader uses release `parallel_workers` with four slots per worker and lazy inversion at both counts. Oversubscription, a serial scanner and a different CPU preclude transferring its scaling to #3923. Some unchanged A/A comparisons themselves exclude one. For example the held Wikipedia serial A/A is 1.166 [1.053, 1.292]. Small differences are uninterpretable.

The held phase rotates a 238-byte alphabet and uses level 6. The controls include 112 complete h blocks from independent English Wikipedia ranges and the repository's Wikidata corpus (431 blocks), plus source and deterministic random data. Every held non-pattern wall interval contains one. These intervals also allow meaningful losses, particularly on parallel Wikidata. See [full numbers](results/summary.txt) including faults, RSS and A/A. There is no claim of guard parity.

## Correctness and disposition

All 73,812 ternary last-column and primary combinations through length eight were checked for the sparse route. 32,263 accepted and the rest deferred. The reference follows the forward inverse permutation. It also checks 500 seeded cases, long runs and the wrong-phase counterexample. The four packed constructors and consumers passed through length seven at all origins and size/alphabet edges through 900,000. [Verification log](results/verify.txt).

The parallel and serial readers also received 150 valid and damaged compressed inputs, including stream joins, truncations, randomized bit mutations, block CRC and combined CRC. For release, guarded, cursor and staged the complete byte stream, EOF or error text and kind, delivered counts and up to two error returns matched byte for byte. [Transcript digests](results/errors.sha256). The separate eligibility trace on the same inputs recorded 148 copy successes and 42 fallbacks. These tests only cover the stated bitstreams.

The [original prototype suite](results/suites.txt) exposed two incorrect memory expectations for successful table-free calls. A separate trace-only change keeps the original capacity-growth assertions on a nonperiodic input, adds zero-table assertions for the original periodic data, and propagates the actual branch through the wrappers. On this VM the unmodified release also failed its CPU-topology check with five physical CPUs visible under a quota of four. With affinity limited to four, the corrected suite passed all 330 enabled tests, seven ignored. The original prototype separately passed the normally ignored Wikidata ×4 plan test. Timings use the original trees. See [accounting and compatibility details](NOTES.md).

The checked [mutation campaigns](results/fuzz.txt) ran 27,089 classic cases, 577 reader-API cases and 403 pipeline cases with zero failures under the project's oracle. Two legacy randomized streams were accepted by libbzip2 and refused by mibz2, the pre-existing documented exception. No blanket equivalence to libbzip2 is claimed.

The dense designs stop here. A separate [exploratory recipe](PRESSURE.md) is prepared for the surviving pattern component. Its code is isolated in [i9/](i9/). A new queue claim needs admission before the root import or queue row. In a separate offline clone the proposed import and a private sample row passed the default branch's exploratory admit and validate commands. No real row, ready signal, physical result or adoption credit follows from that fixture. [Performance policy §2](../../../docs/team/PERFORMANCE-POLICY.md) requires a primary gain, so there is no standalone acceptance registration. A future primary candidate must qualify independently on a different reviewed production pin.

See [reproduction commands](REPLAY.md).
