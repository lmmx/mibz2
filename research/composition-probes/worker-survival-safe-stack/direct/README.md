# Executing the return word carried by an OSF edge

A research continuation of [the worker-survival investigation](../README.md)
under `decoder-composition--worker-survival-safe-stack`, PR #3499.
[Protocol](PROTOCOL.md) · [attempt log](LOG.md) · [replay](REPLAY.md) · [raw](raw/).
The library is 0.5.31 at `36f630fede3cc69cb7c5995becd1f69a59a372b8`.
The historical alignment cell uses the old library and harness separately.

## Whole output decision

**Stop this transfer.** On the [eight shuffled rounds](raw/direct.tsv)
of 0.5.31 Wikidata ×4, A took 1.0543 times stock API time, winning
three rounds. The pointwise interval [0.8772, 1.2673] covers both
useful wins and substantial losses. The [frozen screen](PROTOCOL.md)
required at most 0.95 with an upper bound below one. A also lost on
CPU against W. The measurements give no reason to spend workstation
time on these workers. They do not settle the merit of addresses
independently of page production, evacuation or code layout.

| Paired ratio | API through Vec | Wall through consumption | Whole-child CPU |
| --- | ---: | ---: | ---: |
| A / S | 1.0543 [0.8772, 1.2673] | 1.0974 [0.8779, 1.3718] | 1.0471 [0.9430, 1.1627] |
| W / S | 1.0728 [0.8502, 1.3537] | 1.0604 [0.8685, 1.2948] | 0.9896 [0.8533, 1.1477] |
| A / W | 0.9828 [0.7601, 1.2707] | 1.0348 [0.8491, 1.2613] | 1.0581 [0.8890, 1.2594] |

Arithmetic means in ms, maximum resident KiB across processes and mean
number of minor faults. There were no major faults on these 24 calls.

| Worker | API | Through consumption | CPU | Peak RSS | Minor faults |
| --- | ---: | ---: | ---: | ---: | ---: |
| S | 5422.02 | 6765.31 | 6406.34 | 933488 | 244588 |
| W | 5686.10 | 7003.04 | 6308.10 | 932744 | 244515 |
| A | 5685.93 | 7341.01 | 6768.92 | 932840 | 244576 |

The 1-minute host load ranged from 19.43 to 31.99 on the five visible
CPUs. The shared cgroup throttled during every process. Other work,
including local library tests, continued outside the timing lock.
The absolute times cannot be compared with a physical i9 result.
No round is excluded, corrected for host load or substituted.

A separate [control audit](raw/control-dispatch.tsv) on the 928 matched
large blocks found the same 235,675,648-byte page extent as A. S copied
130,120,896 bytes to dead links and W copied 65,061,360. A evacuated
everything. That adds 105,554,752 destination bytes versus S and
170,614,288 versus W. These are logical transfer counts. There is no
measurement of cache-line traffic or attribution of elapsed time to those
copies alone. The smaller projected C moved fewer bytes in development
but lost the CPU selection. The frozen comparison stops at three forms.

The [JCC-32B build](raw/jcc.tsv) gave A / S of 0.7265 [0.4348, 1.2139]
for the API, 0.8765 [0.4684, 1.6403] through consumption and 0.8520
[0.7479, 0.9706] for CPU over four rounds. W / S also improved in
this build, giving A / W CPU of 0.9770 [0.7791, 1.2252]. The stock
process averaged 5864 ms user and 2801 ms system in this cell, compared
with 4272 and 2134 ms in the primary cell. Between-cell differences
mix machine conditions and layout. This exploratory comparison neither
isolates alignment nor overturns the primary decision.

## Other paid observations

Ratios are A / S, paired within each corpus and layout. The reader
clock includes consumption up to EOF. Native is the public ×4 call
without the service-target override. Held uses only the last eight
windows, with the same request for ten workers as the primary call.

| Cell | Rounds | API | Through consumption | CPU |
| --- | ---: | ---: | ---: | ---: |
| [held](raw/held.tsv) | 4 | 0.9192 [0.2492, 3.3906] | 1.0394 [0.2692, 4.0129] | 1.0235 [0.3436, 3.0485] |
| [native](raw/native.tsv) | 3 | 0.7761 [0.3816, 1.5786] | 0.7718 [0.3680, 1.6188] | 0.9245 [0.5905, 1.4473] |
| [pool](raw/pool.tsv) | 3 | — | 1.0506 [0.6321, 1.7463] | 1.0148 [0.9481, 1.0861] |
| [text](raw/guards.tsv) | 4 | 1.1570 [0.5585, 2.3967] | 1.1313 [0.5555, 2.3038] | 0.9941 [0.6961, 1.4197] |
| [text_x8](raw/guards.tsv) | 4 | 0.4493 [0.2382, 0.8475] | 0.4560 [0.2311, 0.8996] | 0.5510 [0.3235, 0.9385] |
| [runs](raw/guards.tsv) | 4 | 1.1646 [0.3787, 3.5820] | 1.1863 [0.3685, 3.8192] | 1.2366 [0.5554, 2.7534] |
| [records](raw/guards.tsv) | 4 | 1.0516 [0.8077, 1.3691] | 1.0510 [0.8080, 1.3671] | 0.8776 [0.7102, 1.0845] |
| [pattern](raw/guards.tsv) | 4 | 1.7285 [0.9516, 3.1398] | 1.7248 [0.9521, 3.1244] | 1.6496 [0.6388, 4.2597] |
| [random](raw/guards.tsv) | 4 | 1.0429 [0.2743, 3.9647] | 1.0428 [0.2746, 3.9600] | 0.9649 [0.3249, 2.8651] |
| [onebyte](raw/guards.tsv) | 4 | 1.2375 [0.5294, 2.8927] | 1.2376 [0.5304, 2.8874] | 1.0760 [0.5631, 2.0560] |

Guard CPU point estimates above 1.03 occurred for runs, pattern, onebyte.
These small, noisy process measurements cannot isolate the cost of
the worker. All seven enter the screen without exceptions.

All 202 paid observations including development and the historical
alignment cell took 453.542 child CPU seconds in total, against a
1,800-second cap. The [ledger check](validate.py) verifies seeds, round
order, per-worker executable consistency, length, consumption and the
screen. The primary threshold, W comparison and guard condition failed.
Held and JCC-32B direction and the peak RSS guard passed. This decision
applies to the selected construction on this shared VM only.

## Development choice

The VM has five visible logical CPUs sharing a four-CPU cgroup quota
with other work. The [environment](raw/host.txt) is independent of the
test topology. A fresh process per arm and a common timing lock do not
eliminate contention. Intervals are pointwise two-sided Student intervals
on round-paired log ratios. Lower is better. The denominator is S unless
specified. The primary wall clock stops at the return of the complete
Vec. Through-sum adds consumption and CPU includes the whole child.

[Eight rounds](raw/dev.tsv) on the first four windows selected **A**
by the smallest whole-child CPU geometric ratio. These are selection
observations only. The intervals overlap one on both primary clocks.

| Arm | API | Through sum | CPU | Peak RSS ratio |
| --- | ---: | ---: | ---: | ---: |
| W | 1.224 [0.882, 1.699] | 1.202 | 1.167 [0.828, 1.645] | 0.997 |
| A | 0.781 [0.589, 1.035] | 0.834 | 0.832 [0.616, 1.126] | 1.000 |
| B | 0.803 [0.562, 1.147] | 0.975 | 0.904 [0.584, 1.399] | 1.004 |
| C | 0.875 [0.601, 1.273] | 0.920 | 0.935 [0.676, 1.293] | 1.007 |

The first control W tests the earlier #3499 wide-mask worker. For separate
physical context, #3502 used fixed self-describing 16-byte slots and a
windowed expander. The previous [i9 readback](../../../../frontier/deltas/2026-12-16-cross-stage-spell-direct-readback.md)
held that worker at a 1.18% API time reduction despite a much larger VM estimate.
There is no cross-machine ranking here.

## Transfer validation

[All success routes](raw/transfer-check.tsv) for S, W and A returned
the exact 838,800,784-byte result. The comparison checked complete bytes
against libbzip2 plus SHA-256. A separate [dispatch audit](raw/dispatch.tsv)
saw one accepted direct allocation with ten workers on the overridden
topology, and no accepted direct placement in ordinary VM dispatch.
Both reached Open on 932 blocks. The addressed path took 928, covering
106,009,876 of 106,270,324 retained visits. Four blocks fell back at
the size cutoff. A moved 235,675,648 tape bytes into dead links.
The selected and control workers also matched the held-out 135,900,157
bytes and the JCC-aligned x4 reference. No refitting followed selection.

A separate [glibc allocator diagnostic](raw/alloc-x4.tsv) reports peaks
of 1,133,609,941 B (S), 1,132,346,131 B (W) and 1,134,310,515 B (A).
A requested about 0.7 MB more than S with 361 malloc and 881 realloc
calls versus 375 and 903 for S. Each made 61 calloc calls. These are
single instrumented executions. Worker reuse and scheduling vary and
a requested heap byte need not become a resident page. See also the
[training diagnostic](raw/alloc-train.tsv).

The 98 [differential cases](raw/cases.tsv) compare each worker with
stock using the [complete stock transcript](raw/transcript.txt) of
Debug errors, decoded length and hash for successful vector routes, and
prefix length, fold and wrapped error or EOF for the lending reader.
They include exact header, selector, code length, origin, truncation,
block CRC, trailing-data, periodic and mixed-stream cases. B and C
passed respectively 93 and 95 focused library tests with five ignored
each, including both packing tests on C.
The A library suite passed 282 tests with six ignored and no failures,
including whole-output assembly and the 20,000 crafted permutation cases.

## What changes

A retained-rank edge has to transport a word through the permutation,
the cutting sentinels, the segment pages and the final spelling pass.
A literal already fits in that field. Can all its other values be
instructions for the last writer? Avoid the split inline/LONG book, the
length vector, deduplication and the separate interpretation of long
slots. Keep every stage that provides the field, verifies it, spells it
and returns the final allocation in the price.

| Arm | Representation at the OSF boundary |
| --- | --- |
| S | Unmodified stock decoder |
| W | Stock with #3481 W_SPELL_V4 from #3499, the collective spelling control |
| A | Literal or executable eight-byte-unit address of a length-prefixed word |
| B | Ordered formation and register-cached reduction from #3499, then a compact ordinal for a single four-byte descriptor |
| C | B with 12-bit projected tape and evacuation of only unread pages |

The [geometry oracle](geometry.py) counted 8,775,312 retained visits
across the 82 Open blocks in the first four Wikidata windows. Of those,
7,126,635 were byte literals. The nonliteral visits collectively represent
66,672,635 pre-RLE1 bytes. With the final letter included, eight-byte
alignment costs 4,915,808 bytes including 64 bytes of tail room per block,
1.0230 times stock logical book bytes. That number measures occupied
prefixes, not worker allocations. A, B and C each reserve up to 128 KiB of
address arena in a worker, including the B/C 16 KiB descriptor prefix.
Old vectors can remain live after a fallback. Allocation, RSS and faults
have separate ledgers.

**A.** For live prefix length w > 0, record the extra length w and the
w prefix bytes followed by the band's final letter. Encode `256 + offset/8`
in the edge. A code below 256 is its own byte. Equal words may be copied
more than once. No intermediate word from the reduction survives the
seal merely to keep an address stable. [Seal](seal.rs) and [spelling](spell.rs).

**B.** A code above 255 indexes a packed descriptor. Word bodies are even
aligned. In a bounded 128 KiB arena an even offset divided by two fits in
16 bits, leaving 16 bits for the extra length. The descriptor load gives
both facts together. A guarded 64-byte copy covers the common range and
a bounded exact copy covers other lengths. This is a joint test with
ordered induction. A to B is not an isolated estimate of the cost of
indirection. [Staging](address.py).

**C.** At most 3,140 nonliteral records were required by a training block.
With 256 literal codes that fits in 12 bits. For a group of 16 codes,
write an already usable 16-byte literal projection and a single 64-bit
integer holding their high digits, one four-bit digit at each position.
Fold each digit onto its low bit with shifts by one and two. The
`0x1111111111111111` selection is immune to neighboring digits because
only the four bits starting at each retained position contribute. A
nonzero digit both identifies an expansion and supplies the missing high
part of its ordinal. Walk the set bits in order, overwrite each exception
and restore the displaced projection. A short final group masks all
digits beyond the certified prefix. [Projection](project.rs) and
[exhaustive packing tests](project_tests.rs).

## Commit and fallback

The constructor checks the code against both the packed-edge sentinel
and the tour alphabet. C also rejects a 3,841st nonliteral record. Any
oversized length, exhausted address space or unequal weighted output
length clears the provisional book and band list. The live nodes and
FlatSlice tape are intact, so the stock seal can still execute. A failed
FlatSlice construction takes the existing wider fallback.

The successful tour covers all m rows exactly once, in a single segment
cycle through the marked row. Thus the multiplicity-weighted length
checked at construction is also the total expansion of the trajectory.
Until the output reaches the tape, even speculative copies fit below
the protected boundary. A page which cannot finish there is restarted
at its saved output offset. A and B copy all pages into dead links.
C traverses just the unread suffix, preserving page indices. With
m ≥ 65,536 there are at most `floor(m/256) + 98` pages, at most 128
u32 slots apiece, so the tape always fits after this commitment.
If the tour certificate fails, the links have been restored and a bounded
marked walk with the stock period repeat handles shorter cycles.
Periodic doubled training prefixes exercise that branch. Three isolated
post-selection [seal](seal_tests.rs) and [tour](spell_tests.rs) unit tests
passed. They check both live-node widths, the last permissible book byte,
maximum prefix length and sentinel collision, an immediate page rollback
and link restoration before a two-orbit fallback.

The address guard admitted 81 of 82 training blocks. One 65,112-row
block is below the deliberately conservative page cutoff. The 81 blocks
used 19,484,672 bytes of tape extent with ordinary pages and 14,613,504
with projected pages. C moved 8,211 still-live pages, 3,153,024 bytes,
on crossing. Extent includes page slack. Measured bytes written into the evacuated suffix on the
same 81 blocks were 10,108,948 for [S](raw/audit-s.tsv) and 5,054,560
for [W](raw/audit-w.tsv). [C](raw/audit-c.tsv) therefore cut this specific
write volume 68.81% versus S and 37.62% versus W. A and B moved the
full tape, 1.93 times S and 3.85 times W. This is one transfer, excluding
the cost of constructing each page and spelling its contents.

## Historical controls and caveats

The original 0afb91df full_safe release library suite passed 272 tests,
with six ignored. [Verification](raw/legacy-check.tsv) holds the matching
stock and W results. Five success routes matched complete bytes, SHA-256
and the contiguous fold, including 838,800,784 bytes on Wikidata ×4.
Eleven deliberately invalid streams matched typed errors across sequential,
parallel, reader and guarded placement. An original check that called
every mutation malformed failed even on stock. Flipping onebyte's origin
within the period and truncating text_x8 at a member boundary are both
valid. They are explicitly retained as successes.

The repaired original [runner](../bench.py) captures both descriptors in
temporary files before wait4 and bounds failure diagnostics. A [regression
test](harness_test.py) writes 256 KiB on each descriptor on both success
and failure. The [verification driver](../driver.rs) never formats complete
vectors on mismatch and now truncates the last stream or flips a CRC.
Both historical triggers [pass](raw/repaired-verify.tsv) with six deliberate
errors each on the old library. Historical performance observations still
refer to the original executable.

The original H source contained unsafe target-feature calls. The archived
pin documents what ran then. In this branch H now forbids unsafe code
and the updated combined overlay was separately compiled through Rust
metadata emission. This carries no timing claim for the revised H.
The earlier combined worker's default reader CPU ratio was
0.9830 [0.8941, 1.0806] against a 0.96 target. Its text_x8 guard was
1.0470. The [deferred JCC-32B cell](raw/legacy-jcc.tsv) compares only
standalone W with historical stock through the two-worker lending reader.
W/stock was 1.1735 [0.7339, 1.8763] through EOF, 1.0660
[0.6880, 1.6517] for CPU and 0.9996 [0.9991, 1.0002] for RSS,
six shuffled pairs. This is unresolved. The old registration threshold
remains unmet.
