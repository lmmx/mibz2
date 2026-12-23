# A deferred OSF tour for contiguous placement

This extends the investigation in [#3481](https://github.com/lmmx/mibz2/pull/3481).
All changes live in the research probe. The tested interface returns a
complete, contiguous `Vec<u8>` from `decode_parallel`. No caller buffer, lent
reader, previously decoded member, supplied edit list, or offline table
participates in that call.

**[HOLD on Wikidata ×4](#time-to-return-the-complete-vec)**. Direct
spelling in the return allocation cut measured API CPU to 0.844× stock.
Elapsed API time was 0.916× [0.744, 1.126] on this busy VM. The
confidence interval misses the registered gate.

## What the new job owns

The useful distinction in the 0.5.31 placement pool is between knowing a
block's **length** and owning its **destination**. The planner knows the
length as soon as it can certify the RLE1 edits and ordered cycle. It
can let a different worker materialize the bytes later. To assign a
slice, the pool needs the lengths of this and all preceding blocks.

A 96-segment tour already identifies the page order, and every page is
a list of executable word codes. Swap ownership of the sealed dictionary
into that same job. One finish task can spell the final bytes directly,
including RLE1 corrections, and check their CRC in tiles. No out-tail
evacuation or materialized pre-RLE1 block crosses the queue for accepted
jobs. The unassigned output tail stays disjoint under the existing lock.
The [invariants and fallback](PROGRAM.md) and [allocation refinement](LIFETIMES.md)
explain which state remains alive and how an admission failure recovers.

The [information-retention audit](https://github.com/lmmx/mibz2/pull/2609)
already identified the tour order as paid information. The earlier
[settlement](https://github.com/lmmx/mibz2/pull/3473) and
[commit frontier](https://github.com/lmmx/mibz2/pull/3489) worked inside
a decoder worker. Here the unspelled tour itself is the unit scheduled
by [prefix-budget placement](https://github.com/lmmx/mibz2/pull/3486).
The [frame owner](https://github.com/lmmx/mibz2/pull/3490) showed the
cost of constructing in newly faulted result pages. Here construction
uses worker scratch and leaves first touch to the final writer.
The [original #3481 edits](../README.md) have a different consumer.
Its [previous observations and gate misses](RECOVERY.md) remain scoped
to the earlier experiment.

| Arm | What happens after the tour |
| --- | --- |
| S | Stock 0.5.31 spells the intermediate, finds runs, then copies or expands with CRC. |
| B | [#3567](https://github.com/lmmx/mibz2/pull/3567) B3_movups uses its self-describing dictionary with the same placement contract. |
| E | Earn edits first, spell and checksum in the pending buffer, then copy on assignment. |
| Q | Earn the same edits, transfer the unfinished tour, then spell and checksum in the permanent slice. |
| T | As Q, with a bounded hot tile and bulk commit, plus a direct path for oversized pages. |

Q versus E prices the entire deferred handoff. Their storage lifetimes,
evacuation and writer implementation differ together. T versus Q probes
the cost of staging and transferring contiguous tiles. Comparing B and S
retains the strongest spelling control used by the recent whole-output
experiment.

The [release binary fingerprints](results/binaries.txt) include the
1,290-byte direct page speller in both Q and T. Each has one `pmovmskb`
and one `packuswb` site there. E also contains this code because the
finish task branches on presence of a stored digest. E's accepted
jobs carry that digest and zero linked page bytes. The audit counters
separate active work from symbols merely retained by the linker.

## Time to return the complete Vec

**HOLD both writers.** Q removed the intermediate for 99.996% of
the result, used less tracked memory and reduced measured CPU. The
elapsed result is inconclusive. T also missed the stock and B3
point targets. Neither passed the registered development screen.

The [56 paid calls](results/paid.tsv) complete the cumulative budget
of 250 with the original 194. All calls kept their planned order
and returned the expected fold and allocation. On the primary input
the ten-worker placement path ran in all 40 calls. The [launch log](results/launch.txt)
preserves each exit status. [Machine, input and binary pins](results/environment.json)
identify the shared VM and the exact verification files. See the
[complete score](results/score.txt) for all contrasts and intervals.

The first table gives medians across eight shuffled rounds of
Wikidata ×4. Through read includes the full-result fold. API CPU
includes all threads and uses process clock ticks. RSS is per-process
peak resident memory. Faults are API minor faults.

| Arm | API ms | Through read ms | API CPU ms | Process CPU ms | RSS MiB | API minor faults |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| S | 5,029.2 | 6,534.1 | 5,100.0 | 5,503.0 | 910.3 | 221,145.0 |
| B | 5,039.7 | 6,208.9 | 5,135.0 | 5,464.3 | 910.2 | 221,078.5 |
| E | 5,689.9 | 7,575.8 | 4,945.0 | 5,498.9 | 911.0 | 221,390.0 |
| Q | 5,181.9 | 6,492.3 | 4,900.0 | 5,189.9 | 903.9 | 219,500.5 |
| T | 5,287.7 | 6,795.7 | 5,125.0 | 5,707.2 | 904.4 | 219,655.0 |

Each ratio below is a geometric mean of eight paired values. Intervals
are two-sided 95% Student intervals on paired log ratios. Faster counts
rounds with a lower API time. A ratio below one favours the first arm.

| Pair | API ratio [95% interval] | Faster | Through read | API CPU | Process CPU | RSS | Faults |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| B/S | 0.992 [0.815, 1.208] | 4/8 | 0.914 | 0.974 | 0.960 | 1.000 | 1.000 |
| E/S | 1.094 [0.841, 1.422] | 4/8 | 1.053 | 0.922 | 0.928 | 1.001 | 1.001 |
| E/B | 1.102 [0.810, 1.501] | 3/8 | 1.152 | 0.947 | 0.966 | 1.001 | 1.001 |
| Q/S | 0.916 [0.744, 1.126] | 4/8 | 0.933 | 0.844 | 0.849 | 0.993 | 0.993 |
| Q/B | 0.923 [0.766, 1.112] | 6/8 | 1.021 | 0.866 | 0.884 | 0.993 | 0.992 |
| Q/E | 0.837 [0.612, 1.146] | 4/8 | 0.886 | 0.915 | 0.915 | 0.992 | 0.991 |
| T/S | 1.025 [0.778, 1.352] | 4/8 | 1.012 | 0.991 | 0.987 | 0.993 | 0.993 |
| T/B | 1.033 [0.749, 1.425] | 2/8 | 1.108 | 1.017 | 1.027 | 0.993 | 0.993 |
| T/E | 0.938 [0.705, 1.248] | 6/8 | 0.961 | 1.075 | 1.064 | 0.992 | 0.992 |
| T/Q | 1.120 [0.892, 1.407] | 2/8 | 1.085 | 1.175 | 1.162 | 1.000 | 1.000 |

The Q point ratios beat S, B and E, but its upper API bound vs S was
1.126. Its own median exceeded S's median and it won only four of the
eight S comparisons. The paired geometric mean is sensitive to the
large individual swings here. Through-read Q/B was 1.021. T's extra
staging did not recover a useful gain on these data.

The Q/S API CPU ratio was 0.844 [0.728, 0.977] with six wins. Q/B was
0.866 [0.776, 0.966]. A post hoc split using the same paired estimator
on the raw user and system columns helps limit the interpretation.
Q/S user time was 0.944 [0.803, 1.109], with four wins. System time
was 0.632 [0.523, 0.764], lower in all eight pairs. Minor faults
fell by less than 1%. No API recorded major faults. Q's median peak
RSS dropped by 6.4 MiB. There is no direct measure of memory bandwidth,
cost per fault or why system time fell.

The VM exposed five CPUs and a shared four-CPU quota. A cooperative
lock timed out before any launch. The single grid then ran with
concurrent load. Primary children received 12.9–25.4% of cgroup CPU,
median 19.0%, and the group throttled 43–126 times per child lifetime.
Stock API times ranged from 4,098 to 8,116 ms. The intervals describe
this small shared-VM sample. They cannot account for arbitrary changes
in concurrent work.

### Guard API times

| Case | Placement width | Stock ms | B3 ms | Q ms | T ms | Q/S | T/S |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| text | 0 | 4,551.19 | 3,165.81 | 3,049.90 | 5,433.96 | 0.670 | 1.194 |
| random | 3 | 1,096.68 | 99.26 | 285.41 | 121.24 | 0.260 | 0.111 |
| records | 3 | 221.76 | 345.31 | 183.42 | 380.64 | 0.827 | 1.716 |
| runs | 0 | 202.45 | 813.76 | 221.32 | 203.77 | 1.093 | 1.007 |

One point per arm cannot clear a guard. T took 1.19× stock on text
and 1.72× on records. Q took 1.09× on runs, with process CPU ratios of
1.59 on runs and 1.24 on records. Random Q/B on API was 2.88 even
though neither admitted an edited job there. The large spread on these
unexercised controls means timing cannot isolate a spelling effect.
See the refusal counts below.

### Disposition

Keep the executable representation as a research result. The useful
question for a new investigation is whether the CPU effect survives
with isolated first-touch costs and a refusal path that reuses completed
construction. Charge all output faults to the API on the main comparison,
and distinguish those costs in an independent diagnostic. Keep B and E
as matched controls. Do not extrapolate the CPU ratio to an unrestricted
i9, retune this sample, or spend on a workstation run from this result.
The existing qualification and release work remains separate.

## Structural result

The ×4 input has SHA-256
`0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`.
The output is 838,800,784 bytes with SHA-256
`02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`.
All five service-mode audits selected ten workers. S and B each completed
932 relevant walks. E, Q and T each admitted 932 programs and declined
none of the attempted large blocks. Those jobs accounted for
838,790,648 raw bytes and 838,765,216 final bytes. Small blocks still
accounted for 35,568 returned bytes through the existing machinery.
The largest single boxed Q job sampled on publication occupied 269,000
bytes besides its command tape. The corresponding high-water snapshot
over the publishing, free and pending jobs was 7,526,920 bytes. This
excludes concurrent privately held jobs. At join those are accounted
for as well.

For Q and T alike, command pages total 236,302,336 bytes over the call,
averaging about 254 kB for a job with about 900 kB of raw rows. The
logical opportunities are the intermediate spelling, evacuation, run
scan, and final pass over that intermediate. Final writes, edited word
discovery, first touch, CRC and command traffic remain. These counts
do not measure DRAM traffic. The distinction matters for T, which can
still write every staged byte twice.

### What disappears from the old buffer

The [earned census](../results/census_ew_x1.txt) gives 12,026 RLE1
substitutions per copy over these blocks. Under that correspondence,
the stock [planner](../../../../src/rle.rs) has a logical scan span of
838,790,648 bytes. At five input bytes per run, the stock
[writer](../../../../src/placed/contiguous.rs) has
838,790,648 − 5 × 48,104 = 838,550,128 literal source bytes.
It regenerates the other 215,088 destination bytes from its run list.
Together with the intermediate spelling that describes 2,516,131,424
bytes of logical spans on the same buffer. Q removes these uses. The
sizes do not count retired loads, overlapping stores or cache misses.
Q still produces and reads command pages, looks up words, writes the
entire destination, checks it and pays the cost of earning the edits.
A contiguous read from a hot buffer can cost much less than its size
suggests.

### Live allocations in the untimed ×4 audit

| Arm | Buffers | Byte buffer capacity | Boxed programs including dictionaries | Edited metadata vectors | Named bytes at join |
| --- | ---: | ---: | ---: | ---: | ---: |
| S | 42 | 75,599,462 | 0 | 0 | 1,083,294,814 |
| B | 44 | 79,198,922 | 0 | 0 | 1,087,881,368 |
| E | 42 | 75,599,410 | 5,712 | 360,952 | 1,084,728,790 |
| Q | 43 | 37,642,144 | 7,868,312 | 369,820 | 1,058,272,024 |
| T | 43 | 38,454,720 | 7,651,224 | 373,912 | 1,057,978,226 |

Each total includes the 962,315,200-byte pre-shrink output budget.
The returned capacity was 838,800,784 bytes. Q's tracked workspace
apart from that output decreased from 120,979,614 bytes on S to
95,956,824 bytes. Some tiny columns still exchange buffers reserved
for the nominal stream level. A different schedule can change this
snapshot. The table excludes process overhead and stacks, including
T's 64 KiB per active writer. See the [measurement details](REPRODUCE.md)
and the separate peak RSS results.

## Coverage and refusals

The revised Q [release Open suite](results/tests.txt) passed all 60
active cases, with five inherited ignores. That includes the four new
checks on pages, oversized words, reusable buffers and failed cycles.
The [initial Q prototype](results/initial/library-tests.txt) also
completed the broader library suite with 287 passes and six ignored.
Only the Open suite on the revised build is part of this preflight.
An [optional second library run](results/optional-library.txt) on
the revised build was stopped after measurement to meet the bounded
deadline. It recorded 186 passes and five ignores, with 103 tests
unfinished or unrun. It has no full-suite verdict.

All [80 full-result checks](results/verification.tsv) matched length,
SHA-256, fold, returned capacity and placement width within each mode.
Both ×1 and ×4 ran under native dispatch and forced placement for the
five release builds. The five additional instrumented builds used
the forced topology. Every ×4 fold was 8,821,857,777,123,572,288.
The [tiny](results/differential-small.tsv) and
[full-block](results/differential.tsv) disturbance suites total 646
executions per build on 579 distinct compressed inputs. Release S, B,
E, Q, T and the Q audit matched 89 successful full-result digests
and 557 exact public errors, covering 14 kinds including 300 block CRC
and 23 stream CRC errors. The five release widths agreed on every
success. The Q audit accepted a new program in 11 successful full-block
cases, eight with one such job and three with two. The tiny family
exercised none. Malformed-input parity alone does not establish that
any particular speculative task ran before the error.

The guard audits found zero accepted programs. Random and records
succeeded in placement with three workers and no attempts. Text ×8,
runs and pattern attempted work before returning through the ordinary
decoder. In particular E, Q and T each declined 120 attempts on text
and one on runs. The pattern totals were 11, 10 and 21. These are
counts from single untimed schedules. The pool can abort speculative
work at different times. A return width of zero does not imply zero
cost, and a poor result on these inputs can still expose a real risk.
A future transfer should price avoiding duplicate construction on local
refusal. It must retain shaped replay on global failure.

## Evidence and scope

The [pre-data protocol](PROTOCOL.md) fixes the controls and gates.
[Reproduction and measurement](REPRODUCE.md) documents the staged
Rust builds, hashes, command lines, forced routing and error checks.
[Recovery](RECOVERY.md) accounts for the earlier failed validator and
the original evidence. The pinned release source is
`36f630fede3cc69cb7c5995becd1f69a59a372b8`. All arms request ten threads.
The VM's native dispatch bypasses placement, so the comparison uses
the repository's service topology override. This is a VM experiment.
It does not predict an i9 time or qualify a production change.
