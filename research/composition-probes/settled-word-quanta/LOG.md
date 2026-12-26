# Investigation log

## F0 — control and event census, before data

26 December 2026, base 935239c7f9eabd1a01b87fd8a29988d78bde0fb6.
One investigation through 27 December 02:29 UTC at most. Use the budget
on distinct justified methods. Keep failed decisions. No physical spending
in this phase. A subsequent comparison needs its own forecast and rule.
The model receipt is stale. Use the 0.5.35 cost-map overlay and explicit
sensitivities, separating the current wall anchor from incremental prices.
Attenuate positive composed savings with plan.py's 0.1641 overlap term.

**Control profile.** Count executed work of the default fresh-output
producer, editor, chase and final speller. Do not time the workspace.
Use 21f17ee6f953542e4b5af5fb3642739f47c90245 on bench-data, the pinned
twelve windows, SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915.
Rebuild with examples/windows, check libbzip2 independently and compare
every block including runts, every CRC and the concatenated stream.
Rust 1.99.1 (58cf8f9c3), locked default features, fat LTO, one codegen
unit. D uses default flags. J adds
`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`.
Require equality of logical events across layouts, including successful
endpoints. If an instrument fails, repair it and retain the failure.
Hold out the last 116 of the 233 Open blocks in file order from pricing
and selection. Only global control identities may use all blocks before
the shortlist. Reserve distinct chunk c07 as an external check. Do not
tune against the held set.

**Forecast.** Expect 431 blocks, 233 Programs, 26.57M visits (±0.5%),
1.71M LONGs (±1%), 80–83% of Program bytes in LONGs, 12,026 count
edits, zero final RLE1 filters and 100% of committed Program bytes
entering CRC. On the first 117, predict 30–50% of LONGs exceed 64 B,
fewer than 1% of LONGs take checked spelling, 90–99% of CRC bytes
are in full 64-byte groups in calls of at least 128 bytes, and fewer
than 10% of output bytes are scanned as unique LONGs for RLE metadata.
Count short, checked, edited and zero-width cases separately. Check
instructions in the current and prior binaries before transferring i9
prices. Split-store opportunities are geometry, never observed stalls.

**Decision.** Any unexplained mismatch in a decoded byte, plan length,
CRC, routing or error is a stop until resolved. A forecast miss corrects
the subsequent model, never the forecast. Price at least twenty alternatives
before implementing any. Require a constructive oracle, a nontrivial
paid margin on Wikidata, an identified fallback and memory bound before
building two or three. Include producer, lookups, scratch, seam work,
final CRC, retries and guard risks. Freeze the selection and next
comparison separately. No result based solely on counts, disassembly,
an isolated kernel or a different API qualifies a speedup.

## F0 receipt and F1 design, 02:52 UTC

F0 passed the byte, CRC, pool and layout identities. The first invocation
of census.py raced fixture creation, so the input digest guard correctly
aborted before a decoder ran. Reran after the complete fixture receipt.
[Control report](CONTROL.md) has the counters, prices to distrust and
one miss. Full grouped bytes reached 99.906%, above the forecast ceiling.
Use actual groups and exact tail counts. No branch or gate was timed.

**F1 question.** Which work can post-edit extents amortize across repeated
visits? Inspect only Open 1–117 in order. One deterministic pass per
layout, exact equality required. Before writing any candidate, count
(1) the current store geometry, (2) the LONG decision and page seams,
(3) repeated dictionary extents and phase reuse, (4) the cost of cutting
the existing CRC fold at several thresholds, and (5) short neighbours
that could share work. Use length cutoffs 17, 33, 65, 97, 129, 193, 257,
385, 513, 769, 1025. For gaps distinguish zero, 1–16, 17–63, 64–127,
128+ B. No timing or simulation of a particular processor.

**Forecast.** Averaged over all output phases, expect 1.75–2.20 split
stores per fast LONG, 15–40% more bytes stored than LONG length, and
less than 10% of LONGs next to another LONG on the same page. Expect
repeated LONG visits at the same code in a block to cover 70–82% of
Program bytes excluding first uses. At 129+, expect 30–60% byte
coverage but fewer than 20% of LONG visits, and over 50% of nonempty
intervening gaps below 128 B. At 65+, expect fewer than 30% of repeats
to hit the same (code, phase mod 64) seen earlier in a block. Expect a
3–12% incidence of LONG followed immediately by a nonliteral short.
These last two are diagnostics only, no reopening of stopped mechanisms.

**Decision.** Use exact counts even on misses. A strategy that reduces
bytes at the price of scalar CRC on most gaps needs an explicit remedy.
A phase or adjacency strategy must pay with actual qualifying occurrences.
Count the splits without attributing a latency. Charge every extra pass,
descriptor byte, taken fallback and computation, including construction.
Price 20+ papers and commit a ranking and independent check before building.
If no priced arm clears the engineering screen, proceed to a better
reformulation. Keep the held 116 and c07 out of this decision.

## F1 receipt and F2 capacity census, 03:04 UTC

[Geometry and misses](GEOMETRY.md). Five misses, three hits. The low
prior for adjacency was wrong. It does not rescue a paid page rescan.
One diagnostic endpoint correction is documented with the discarded
digest and a fieldwise equality check. Phase reuse at 65+ is higher
than predicted, but the #4002 held evidence still binds. Seek one
post-edit action per word without a code × phase cache.

**F2 question.** Can the existing dictionary and the 16-bit page code
carry the information without per-visit construction or another chase?
On training data only, count capacities of the actual wire format before
and after edits. Compare 12+2 class bits, 10+4 width bits, 9+5 width
bits and a packed 4-bit width plus dense dictionary ID. Never count the
anchor sentinel. Check how many unedited entries exceed each budget,
how often an edit would overflow one, how often actual size classes
change, and the number of raw dictionary bytes affected. Include inactive
entries. Count the extents of potential word actions at 65+, 129+ and
257+, capped at 1,024, 4,096 and 16,384 B, and the count of work records
needed before the next page-granular 32 KiB flush.

**Forecast.** All training Programs have at least 14 useful wire bits and
at most 4,095 dictionary entries including edits. At least 85% of blocks
fit 1,023 entries per width bucket (17+ escapes and zero-width edits
need separate treatment). Under 40% fit the same bound on all IDs.
Over 95% of edited words have one visit. At least 10% of edits change
the 0..16 / 17..128 / 129+ class. At least 95% of bytes in 129+ visits
are in extents through 1,024, and the busiest tile has fewer than 200
such visits. D and J counts must agree. Inspect training once per layout.
No foreign bytes, held statistics or timings.

**Decision.** Charge any collision and fallback. No extra chase pass,
uninitialized output read, sentinel alias or unverified dictionary
index is admissible. Prefer a prepared slot or size class directly from
wire construction if applicable to at least 90% of training output.
Use a bounded buffer only with a proof covering the last page overshoot,
regardless of the measured maximum. F2 precedes the paper ranking.
No implementation or workstation spend yet.

## F2 receipt and F3 paper comparison, 03:10 UTC

[Capacity and edit transitions](CAPACITY.md). Instrumented control
remained exact and identical in D and J. One forecast missed. 77 out of
6,370 edits changed the three-way width class. All edits were single-use.
A sparse codebook fits on training but is not free. A fixed action budget
is possible by counting visits to the page after the 32 KiB boundary.

**F3 forecast.** Price ≥20 distinct mechanisms, including unsuccessful
controls. Expect flat per-code work, additional tape passes and ordinary
independent CRC calls per gap to have negative net value in at least
one layout. Expect a phase-independent four-lane action at 129+ with a
shared spelling decision to save 0.5–1.8 ms on the x4 call after overlap,
and a 65+ action to recover less. Expect no single paper to close even
one tenth of the 41.877 ms gap to 10 GB/s. These are predictions of
the paper comparison only.

**Terms and rule.** Use the rate sources in prices.py at this checkpoint.
Extrapolate counts by 209,691,304 / 105,295,270 for x1 and leave all
non-Program work and first touch intact. Convert CPU-ms per copy to x4
wall-ms with the 0.5.35 direct-call efficiency. Show unattenuated free
ceilings and apply the calibrated 0.1641 attenuation to every positive
paid difference. Retain negative values in full. D and J have separate
CRC and visit prices. The owner-supplied 6.67 GB/s reference is common
to both, not an observation of J. Show the downside with removals at 90%
and added costs at 125%. Rank by the worse of D and J. Require positive
central paid savings in both layouts and ≥1 ms free room to build, plus
a credible exact implementation and explicit scratch and fallback.
Prefer two distinct approaches with the best margins, at most three.
Prefer a shared decision with an actual scan saving over a stand-alone
change when close. These screens decide where to invest engineering,
not acceptance criteria. If none fit, use the limiting terms to redesign.
Print every component and commit the table and rationale before any
candidate. Freeze the exactness, transfer tests and action-specific
predictions independently. No i9 spend in F3.

### F3 unit details before computing the ranking, 03:14 UTC

Freeze paper.py against the F0–F2 files. The empirical anchors cover
only parts of this design space. Added instruction issue costs one
third of a cycle from ~2.96 IPC in sorted spelling. A branch miss
costs 3.65 ns. Assume 0.55 additional misses per irregular gap loop,
0.20 cycles per short for bounds in safe code and two cycles saved per
fast LONG from combining destination limits. A 128-byte prefix can
save a fifth of the observed length component. Pay two cycles for wider
moves below 65. At 65 use only half the earlier rounded-copy difference.
A dictionary CRC uses each wide body, scalar seed group and tail at
0.40 ns/B scalar and 12 ns of setup per eligible code. 0.40 ns/B
is a hypothesis, below the old VM's 0.93, not a measured i9 rate.

Price a four-lane jump like one native step plus mask and addressing.
A weighted vector pays one cycle and 8 hot bytes premium per vector.
Price seam exits, ticket emission, guard failures, inverse summaries,
power accesses and conservative first-use initialization in both.
Any illustrative fractional coverage without an observed count remains
a hypothesis, with optimistic credit bounded by the actual event count.
These choices are intentionally exposed to disassembly and exact
operation-count checks. They must not be silently refitted after results.

## F3 receipt and F4 implementation freeze, 03:18 UTC

[All 37 prices and selection](PAPERS.md). The original flag omission
in O129 and the one-field repair are recorded there. The two selected
mechanisms are J129 and W65, in that order. No candidate has been built.
Hold the cutoffs, width rules, composition and cost priors fixed across
the two layouts and both held sets. Use actual final words. In particular
the edit transition matrix cannot stand in for the edited lengths.

**Forecast.** J129 saves 0.713/0.707 x4 wall-ms D/J and W65 saves
0.534/0.592 against the common reference. Stress turns both negative.
Current wall time remains unmeasured. On training, expect J129 to need
52–63% and W65 to need 38–50% as many carry-less multiplies as the
original tile CRC after including dictionary work. Including overlaps,
expect 40–49% and 55–67% fewer CRC source bytes read from the output.
Expect one action per chosen visit, no extra page pass, zero fallbacks
on Wikidata and stock scalar-kernel dispatch. On held Open 118–233,
predict 44–60% and 55–72% logical omission for J129 and W65, respectively,
both positive central estimates and J129 ahead on the weaker layout.
For c07 expect 12–45% and 25–60% omission, with less room than on
Wikidata. Count matched guards and retain all misses.

**Proof and tests before any physical registration.** Safe portable
polynomial oracle, isolated residue and jump tests at every residue
modulo 64, zero widths, tape and output edges, adversarial pages, CRC
tiles, oversized words, exact scalar fallback, corrupted streams and
rollback. Compare to bytewise CRC or stock acceptance/error at each
boundary. Exercise all 431 blocks, all four concatenated streams and the
distinct chunk. Compile both stock D/J and matched D/J with AVX2 and
PCLMUL enabled at compile time in *both* arms, Rust 1.99.1. Use only
the public safe_arch 0.7.4 API for these paired SIMD builds, with a
locked scratch dependency. No new or changed unsafe source or generated
unsafe wrapper. Default target versions use safe portable multiplication
for checking the algebra. Do not transfer elapsed figures across these
builds. Check the real code of both controls and candidates.

**Decision.** A mismatch in output, lengths, CRC, capacity, refusal,
mutated input error or layout is a hard stop until fixed, recorded and
rechecked. Price actual work. Require at least 20% fewer CRC output
reads and 20% fewer multiplications on both Wikidata halves, no full
extra code pass, no memcpy or scalar polynomial call in the intended
common fast loop, and positive remaining central paid margin in both
layouts after disassembly accounting. Count newly exposed hot-loop
operations at one issue unit each above already priced work (do not
deduct a removed instruction twice). Distinguish a failed implementation
from the algebra. If a paid survivor remains, prepare one matched public
call screen with stock transfer control and request the normal exact
independent review. A compile-time SIMD illustration alone is not an
adoption candidate. One attempt at most, no unreviewed or cloud timing.
If both fail, use the cost and compiled evidence for the next set.

### F4a checkpoint, 03:32 UTC

The [paired sketches and exactness argument](TRIALS.md) implement only
the selected J129 and W65. Stand-alone independent bit recurrence passed
both algorithms for every 64 × 64 phase pair, adjacent maximum-length
words, full action capacity, random ordinary gaps, long epochs and the
published 123456789 CRC. Reframed c07 passed 372 blocks and 322,200,000
bytes. The first compiled J129 SIMD D binary passed x1, c07, x4
(1,724 blocks and 932 Programs), 237 synthetic boundary assignments
and 425 control/mutant inputs (24 accepted, 401 structured errors,
402 forced direct refusals, 198 extra budget checks). Case inventory
SHA-256 `40df5858211d9f3b4403ca7a1ad3b106ee7b9c3bf817ec74167e37b983a1ee02`.
[First check](results/f4/first-check.txt), [work](results/f4/first-work.json)
and [cases](results/f4/cases.tsv) await full cross-arm verification.

J129 training has 56.89% of the original polynomial multiplies and
45.38% fewer output bytes read, both within forecast. Logical omissions
on held Open are 49.64% and 61.77%. Distinct c07 is 15.92% and 24.54%,
the latter **misses** the W65 lower bound of 25%. No retuning. The first
D disassembly shows substantially more checks in the short loop. Complete
the AOT and portable layout checks, case diff and machine code accounting
before deciding. No physical attempt or timing, no production changes.
Fresh brief confirmed this hold and no open flag.

### F4b implementation screen and F5 census freeze, 03:42 UTC

[Disassembly](results/f4/machine.json) from [the six uninstrumented
builds](results/f4/arms.jsonl) and [the work replay](results/f4/decision.json)
reject **these J129 and W65 implementations**. Both layouts show an
11-instruction recurring short path in the control with two branches
and no stack access. Both candidates have 24, four and two. Seven
instructions alone compute and test d+16 with overflow. Two more
test dictionary capacity, and LLVM spills both dictionary bases.
The actual additional 13 exceed the training allowances of 2.04 and
1.69 on the weaker layouts. Even charging only interior instances,
excluding a short before and after every possible boundary, changes
the worse estimates to −6.44 and −6.64 x4 wall-ms. This is an issue
budget screen. There is no claim of a measured slowdown or of a 1:1
map between instructions and cycles. No request for physical time
on either implementation. Full cross-build validation continues to
test the algebra and identify trustworthy parts.

**F5 input.** Use the F0 traces, first 117 Programs only. Preserve
the second half as a repeat check, and keep a fresh distinct c06
unseen until a new shortlist is frozen. Count maximal runs of shorts
within real pages. Distinguish zero runs, full groups of 2/4/8/16
and prefixes ending at each LONG or page edge. Count a run of length
zero for consecutive LONGs, and include every trailing page run.
For each run, assume a 4,111-byte window rebased just after any LONG
or page break. Page capacity is 256 × 16, so each starting offset is
at most 4,080 in that window. Count also cheaper 16-bit offsets with
65,551-byte windows and the cost of using exact spelling at the end.
Count the starts, visits, last-page residuals and hit coverage. For
a short prefix permuted before RLE edits, count all appended shorts
as exceptions. Model 8-byte offset and width buckets with the real
stop code and separate zero/overflow cases. Count payload traffic,
holes, repeated aliases and transition costs explicitly.

**Forecast.** Training full groups of four cover 89–97% of short
visits, of eight 76–91%, of sixteen 60–84%. At least 90% of
visits to shorts in incomplete groups precede a LONG. The first
short occupies a whole 4,111-byte window in >99% of eligible runs
(enough remaining destination for the view). A naïve 65,551-byte
view abandons 5–12% of LONG visits and 129+ actions. Over 99.8%
of short visits precede the edit suffix in dictionary order. Nine
ordinal bits per width with direct 16-byte slots suffice on ≥96%
of Programs allowing edit escapes. Fewer than 0.5% of short visits
escape even when paying two consecutive 8-byte slots for widths
9–16. An 8-byte scale can alias across a 4 KiB boundary. Count
locations separately from the resulting cache behaviour.

**Rule.** Require D/J agreement and exact reconstruction of all
visits and output extents by run, group and escape class. No
decoder implementation in F5. Reprice at least 20 ways of bounding
and ordering the shared copy/CRC decision, including window tails,
producer costs, useful unrolled edges and remaining scalar calls.
A zero-branch group mask or a second code pass cannot be treated as
free. Read the older T2, deferred-writer and branch-misprediction
stops. A positive in both layouts after work, with <1 additional
weighted operation per short or equivalent compensation elsewhere,
is the minimum for a new build. Preserve the exact refusal boundary,
the page stream and supported scalar features. Pick only the best
two or three. Freeze further tests before using the held samples.

## F5 receipt and F6 price freeze, 03:46 UTC

[Run census and forecasts](RUNS.md). Full groups of 4, 8 and 16
cover 92.40%, 83.87% and 69.04%. The 9-bit ordinal encoding fits
115/117 prefixes and all training blocks with a dense suffix for
overflow, but a 4 KiB stripe exposes 6.49M visits to indices with
over eight distinct live lines. Observed coverage is within the F5
ranges. The 8-bit alternative misses the 0.5% escape target. The
nine-bit count is a feasibility estimate only.

**Price before coding.** Keep F3's absolute rates and its J129 and
W65 scan and producer charges, replacing the 0.2 cycle short premium.
All rebooked short charges are against the 11-instruction control,
8 body plus 3 loop. Grant 3(k−1) fewer issue slots per full group of
k, nothing for partial groups. Pay an extra step for every complete
group, 3 per exceptional exit and 5 per page for grouped control.
Allow 0.025, 0.05, 0.10 and 0.19 extra misses per exceptional exit
at k = 2, 4, 8 and 16. No assumed wins on miss rate or tape. No
collected lookahead test. Price a 12-bit AND at 2 instructions and
a 16-bit zero extension at 1. Charge 3 instructions per run for a
fixed destination view plus 3 more for a clamped base. Using the
existing F4 exact path for terminal shorts costs its actual 13 over
stock, plus page and LONG transitions. Charge 4 extra instructions
for explicit u32 store bounds without a view. An 8-bit view must
also rebase at least once per 16 shorts. Use full 4096 padding for
a masked dictionary, or pay the real swap and band remap volume and
exact escape costs for a dense prefix. In a width stripe, charge
ordinal construction, storage, the exact escape, a split allowance
and at least 0.1 cycles on visits at a crowded 4 KiB index. Keep
every trial stage local to the specified investigation.

**Forecast and choice.** Expect at least one k = 4 or 8 variant
to price positively with a clamped 16-bit view. Expect neither
a repeated explicit bound nor a raw 12-bit mask without grouping
to qualify. Expect a dense prefix to lead on the weaker layout,
the same J129 fold ahead of W65, and no central paid gain above
1.5 x4 wall-ms. Select the top two distinct feasible mechanisms,
at most one additional one for a materially different approach,
positive and at least 1 ms of free room in D and J, less than one
net extra short operation or specific compensation. Include the
largest sources of sensitivity even if multiple rows fail together.
Require a separate census and codegen freeze before any builds.

## F4 final checks, F6 decision and F7 freeze, 03:53 UTC

[All F4 replays](TRIALS.md#f4-final-receipt) passed on twelve
verifier binaries and shared a single case digest
`ced3dccff72121dffb09be4d131889fd213b9bd00ecc9b573f5effb6d1243722`.
Both implementations stopped on issue cost as recorded. New upstream
be7249100 reported the released 0.5.38 i9 x4 call at 125.8 ms with
every CPU allowed, matching the reference. It changes no source,
lock, manifest or toolchain. Keep the immutable control.

[Second set of 40 prices](VIEWS.md). Choose **AC8J** and **DB8J**.
The dense strategy did not lead as predicted. AC8J has the lower
estimated recurring instruction count, but the ordinal table and
initialization could overwhelm it. The J129 math permits a clean
comparison at the higher cutoff. No new decoder arm built yet.

**F7 forecast.** Paid projections in D/J are +0.797/+0.783 ms AC8J
and +0.758/+0.752 ms DB8J. No stressed pass. Expect 1.17–1.29 million
fully sequential groups on training for either. Predict the eight
short path at 68–86 instructions AC8J and 76–95 DB8J, no calls and at
most two stack references at steady state. Expect <3% of short visits
in the exact suffix kernel including group tails. Expect unchanged
J129 omission counts on train, held and c07. For fresh c06 predict
320–420 blocks, 10–45% of Program output omitted, ≥95% of Programs
able to take both layouts' fast dispatch with no stop collisions,
and a smaller benefit than on Wikidata. Publish misses. No study of
its detailed distribution before this freeze.

**Tests.** Compare every block, ordinary public call, direct pool,
per-block CRC, guards and error for the same cases as F4, plus c06,
in both portable and matched static D/J. Test holes, overflow, edit
escapes, dense stop fallback, literal preservation, ordinal aliasing,
last window, all-short groups and every exit. Keep the published F4
action array and fold exactly. Use only safe code and no new target
feature assumption. No discarded trial or unsuccessful build may
serve as an extra hardware run. A correctness failure must be
diagnosed, recorded and retested.

**Screen.** Charge F6's grouped control and actual complete group
mass. Correct any excess exact suffix work at 13 extra operations
per short. Charge producer work beyond F6 including real storage
initialization across jobs, retained copies and translation. In the
unobserved matching builds debit every extra operation on an eight
short cycle above 68 (AC8J) or 76 (DB8J), with no speculative saving
below those numbers. These are 8 or 9 per code plus four group
instructions. Use actual group counts. Check regular long and CRC
paths too. Require a real recurring cycle with eight short stores,
no inner call, ≥20% CRC read and multiply savings on each Wikidata
half, and positive total remaining margin in both D and J on each
half, plus the F4 exactness conditions. Test a claimed margin for
long exits, group spills, producer instructions, misplaced CRC calls
or changed features before proposing hardware. A fail closes this
implementation. A survivor still needs deployable feature dispatch
and the one independent reviewed i9 procedure. No clock data from
this host. Continue with the next set on failure.

### F7a code checkpoint, 04:04 UTC

Both sketches compile under pinned Rust. The [dictionary](layout.rs)
assigns ID ranges before wiring and translates interior metadata.
AC8J preserves the dense slots. If editing reaches the stop, it
translates the pristine edges back, retries with the original capacity
and restores the sparse image on a second refusal. DB8J exchanges
disjoint pairs in place. Neither adds a page scan. The [page loop](group.rs)
tests one visitor at a time. The [edge fixtures](group_edges.rs) and
[six edit-capacity fixtures](layout_edges.rs) passed in the first
AC8J static D and DB8J portable D builds, 311 output assignments each.
The fresh [c06 control](results/f7/fixtures-c06.txt) has 400 blocks,
368 Programs, 331,200,000 bytes. The two census row files agree at
`d11a6a01db703cc249f59a11e42fdcbd91902156e992c343c2054585831a0548`.
All four F4 control binaries passed it with identical verifier rows
`3d78b977568951ae991267359fda8f3299c4d1070912a52488dd6c16fdeeb56b`.

AC8J's unobserved eight-short cycles have 76/79 instructions and
zero stack references. The compiler uses ADD and INC for the biased
width instead of the assumed LEA. The exception path now calls
memcpy for the continuation, though the same loop in F4 was fully
inlined. A further discovery in [the disassembly audit](routes.py)
is that scalar u128 from_be_bytes takes eight BSWAPs and transfers
to vector registers. Recurring regular CRC steps take 50–51
instructions against 27 in the control. These effects were absent
from the paper ledger.

Finish the full matrix. For reproducibility, show a deliberately
favourable subtotal using only the observed short group excess,
the exact tails, the producer changes, and the original long and
CRC charges. Separately expose the CRC excess above the stock
step at the same issue unit, using the shorter regular loop. Give
the speller the longer of the two control paths up to 128, even
if that overcredits small widths. Pay only the excess above that
and all 3 grouping, 6 view and 2 premium dispatch operations on
such LONGs. Grant free continuation, free outside calls and no
ticket or jump excess in this diagnostic bound. If even that
fails, no further hardware justification for this implementation.
There is no inference that issue cost equals elapsed time. The
no-call condition and the precommitted rules also still apply.

### F7b first AC8J attempt fails acceptance, 04:05 UTC

**Stop for repair.** AC8J static D passed bytes, CRC, candidate
boundaries, scalar dispatch, pool and public x1 for all 431 blocks.
The route assertion failed at block 38. Only 187 Programs survived.
[All 46 differences](results/f7/refusal.json) have 18 rank bits,
23 in each half. The initial capacity model correctly allowed 14
bits below the u16 stop, but **missed** the earlier decision at
open.rs:789 and :1391. The four-lane fallback reserves the high
bit for lane tags. A sparse prefix of 8,192 slots makes the test
fail on 18-bit ranks, even though Program uses a different stop
and never takes that walker. The first block then attempted both
fronts and rebuilt entirely.

Preserve the old raw word count at the two decisions, strictly
when the metadata client is constructing a deferred Program.
Keep the actual wide/stop tests, the full safety preconditions and
all normal callers of the four-lane walker. Never pass a relabelled
program to the lane walker or change its eligibility checks. No
precondition on a rank, order or source target is weakened. In
particular the erased code half of each edge still cannot affect
its low rank bits. Expected 233 Programs restored, 46 conversions,
identical scalar output, unchanged CRC action counts and identical
grouped hot paths within padding. A miss triggers another stop.
Repeat all required correctness, case and code checks for AC8J.
No i9 time spent. The unchanged DB8J path remains under test.

## F7c restored coverage, static rejection and F8 freeze, 04:16 UTC

[Full repair and code screen](GROUPS.md). The unfinished pre-repair
portable D build reproduced the exact 46 route differences with
identical rows. Relabelling only the deferred constructor restores all
of them. Both corrected first checks pass x4 and the shared 425-case
diagnostic suite. The remaining portable and static matrix continues.
The new c06 reference checks passed. Its omission of 16.77% is within
forecast. The 04:11 brief at be7249100 confirmed the live lease
without an open flag.

**Stop both implementations.** Lowering AC8J's recurring eight shorts
to 76/79 instructions saves against the original 88. But it still
adds an increment per word against forecast. The group takes the
remaining slice of the page as its whole destination, so the 65,551
view cannot clamp into a preceding page. Exact suffix coverage is
9.03% on training, missing <3%. DB8J meets that target at 1.65%
but spills and needs 97/99 instructions. Both arms call memcpy
on the large continuation. The weaker AC8J estimate changes from
+0.783 to −0.744 ms before charging the CRC or small LONG excess,
and to −1.766 ms including them. No hardware attempt. Treat these
as independent failure modes.

**F8 input.** Still one question. Can a token's actual settled
width remove the extra increment, LONG width load and whole-word
CRC scan? Only the first 117 Programs for engineering prices. Keep
held, c06 and c07 as regression checks. Reserve distinct c05 for
the next implementation, unseen until frozen. Trace payload is
not needed to ship a decoder. For diagnosis only, recover the first
actual spelling of each live slot from the verified reference and
count exact-duplicate pressure with unused entries treated as
distinct. Cross-check every recovered short string against all its
occurrences. The old M3b negative short hash result (dead-ends 195)
rules out a hash just for fewer slots. Price any collision treatment
as extra work.

Count complete support and exact exceptions for unbiased width
ordinals in existing width tags, both above and below the ordinal,
including 9-bit and 10-bit ordinals, width cuts 12–16, the high-bit
guard, working queue storage, edited rows, tape lengths and the
latest possible store in an output view. Requiring all short widths
and all edits is stricter than the F5 spill-count test. Test whether
relabeling just the edited rows (using the existing revert stream)
can certify every exception as LONG, with a clean stock fallback.
Separately count actual CRC gap classes, additional 64-byte quanta,
payload vs rounded stores for different heads, and positions needing
full-size indexes. A full 16-bit source or output view must not
silently depend on truncation or an extra tape.

**F8 forecast.** Width 1–16 in the upper bits of a 9-bit-ordinal
wire will fit with no exception in 90–99% of Programs after placing
all edits into their final classes. At least 90% of Program output
will fit a 65,536-byte LONG tape. A 10-bit ordinal cut at 14 admits
≥90% of blocks allowing exact exceptions but escapes 0.1–1.0% of
short visits. At most 20% of distinct sealed two-byte slots are
exact duplicates. At least 30% of >128 visits need exactly one
additional 64-byte group. Less than 5% of actions have zero following
ordinary bytes. Over 98% of shorts can start a bounded, full-block
16-bit view on entry to a group of eight, counting only terminal
loss, not branches out to a large word.

**Decision.** D/J counts, actual bytes and occurrence consistency
must agree. Use the complete support bound, ordering/capacity
costs and disassembly debits to price another set on paper before
building. Do not tune thresholds to external chunks. Explore both
the ordinary kernel route and explicit vector registers. No claim
of deployable acceleration from ISA-enabled source alone. Reject
a new design without paid margin in both layouts, representation
of all edits and capacity failures, and joint copy/scan work removed.

## F8 result and F8a admission test, 04:24 UTC

[Results and denominators](QUANTA.md). Both input layouts identical.
The 8-byte unbiased token covers 114/117 training Programs strictly,
but only by redirecting final edits. The tape fits in 16 bits on 111.
The 10-bit ordinal cut and destination view forecasts hold. Misses
are short duplicates (47.85%), one additional group at 128 (29.75%),
and flush-bounded empty gaps (8.39%). No per-short hash proposed.
The corrected F7 AC8J verification matrix completed, with every
counter and corpus witness identical across all four builds. Await
the last DB8J static J rebuild.

**F8a.** Before ranking, count strict *joint* coverage. The latest
LONG start fitting is weaker than the entire tape fitting. An 8-byte
aligned token can also address payload directly beyond the short
prefix with a u16 length stored just before it. Price this both with
a 14-bit and a 15-bit view limit, real stop and retry, and with wider
cells to cover more bytes. Test alternatives with a fixed head per
entry, a 16-bit offset (byte or cell units), and an exact length in
the token's upper bits through the head. Include all unused records
and bound appended suffix, input and output guards independently.
Inspect strict group counts including clipped tails and real eligible
CRC geometry for pricing. No candidate implementation.

**Forecast and rule.** Only training data. In both layouts, require
agreement on every input. Expect 100–110 blocks to fit both unbiased
8-byte cells and a 16-bit tape start. Expect ≥90 blocks to fit an
8-byte-cell direct start plus header with a 14-bit ID guard, and
≥105 using the actual wire up to 15 bits. A 128-byte head at a
fixed stride should clear the actual wire for fewer than 90 blocks
on a 15-bit guard. With just 32 cells per width, expect at least
75 blocks to fit all the exact 17–128 classes, all LONGs above
them and the fallback suffix under the actual stop. At least 97%
of training shorts should enter the full-view eight-way loop when
the certificate holds. Require exact agreement of groups plus all
exits with visited codes and no speculative credit outside admitted
blocks. Use these results to price ≥20 choices on paper. Recheck
both old and new guards on real decoder code for any shortlist.

## F7 final matrix, F8a receipt and F9 freeze, 04:29 UTC

[Complete tests](GROUPS.md#complete-verification). The last DB8J
static J checks are exact. All eight binary receipts, counts across
the four fixtures, control case digests and both x4 row identities
are in results/f7. Repricing with these checks reproduces the
frozen results byte for byte. No change to the static rejection.

[F8a](QUANTA.md#f8a-which-tests-pass-together) passes five forecasts.
Fixed head occupancy is the miss. 114 of 117 blocks fit under a
15-bit cap, above the <90 forecast. IDs alone do not make it
cheap to populate the heads. The 14-bit direct form fits 108.
The 15-bit direct form fits 114. Strict ordinal and u16 byte start
together admit 109. Exact-width LONG classes with 32 ordinals each
reach 107. 97.88% of shorts qualify in the strict set. New per-row
geometry sums to every F1 control counter. The scratch digest,
including bands and real guard counts, is dac9a7b48f0234febdd65b4e36d13f4dee0a85a323d0d00a9c22340134d9c105.

**F9 question.** Can an unbiased token supply its own termination
and permit addressing the first quantum without either a width load
or a checked descriptor subtraction? Compare keeping original tape
extents, indexed starts, inline heads, inline full words and exact
medium widths. Compare quota and group alternatives with all three
of production, queue transfer and consumed proof charged. For the
four-lane omission compare the earlier scalar byte swap lowering
against a vector reversal and a combined reverse-and-mask table.
Do not assume static feature flags are deployable. Also price a
version dropping omissions, for attribution only.

**Forecast.** At least one 128-head/8-group vector design will
show 0.30–1.25 ms weaker-layout paid x4 margin and more than the
same choice at 64. Direct source addressing or separately fixed
heads will lead on paper. Expect the additional rewind cost of
fitting a u16 start to erase its advantage over original descriptors.
Expect a portable byte-reversal control retaining the observed BSWAP
lowering to fail, and no stressed gain over 0.5 ms.

**Decision.** ≥20 priced choices. Use F3 rates and overlap. Keep all
eligible CPU work in place except for explicitly removed terms.
Grant savings only on the intersection in the actual unmodified
training traces. Debit relabelling attempts on every Program,
the prior route correction, alternate scalar dictionaries, live
storage, short view ends, per-exit extras and CRC jumps. Use F7
for boundary costs. Count and publish the debits even if they
negate a joint proposal. Compare D/J and stressed values as before.
Prefer the two best distinct **source representations** by weaker
layout paid gain, unless within 0.05 ms and one has materially less
working storage or a true default route. Require paid >0 in each
layout, free ceiling ≥1 ms, exact refusal plan and ≥20% total CRC
read and multiply reductions predicted on training. Hold held,
c06–7 and new c05 out. Check collateral costs separately, never
veto on price from a different corpus. No workstation or candidate
decoder until prices and independent F10 conditions are committed.

### F9 price formulas before ranking, 04:31 UTC

Freeze [46 choices](ordinals.py). Each full group removes 3k−4
instructions from 11k in D, two fewer removed in J. Pay no partial
group saving. Pay 3 for each early exit, 5 per page, 6 for the
clamped view, the F7 exact suffix and changed predictors, 5 for
continuation limits, and the applicable start guards. Price 20 cold
sets of spare and packed vectors (allowing two per worker), clearing
all width tags on each Program, payload population and a hot-byte
transfer debit. Keep every original slot live for rejection. Measure
the split allowance from the mean exposure at the four 16-byte
alignment residues, not just nominal offset zero. A direct source
can hide up to one initial address dependency, centrally one quarter
of the L1 load prior. Count no data miss or first-touch saving.

Keep F3's J ledger, including its 21 marker/position instructions
per jump in addition to a full group. Above 27+21 instructions,
charge the excess. Use 101 for scalar swaps, 69 for reversed vectors
and explicit masks, 65 with a 4 KiB precomputed shuffle that reverses
and zeroes in the same instruction. Pay its footprint and lookup.
Charge full-group costs above the stock 27 steps (50 in the scalar
control). Include a first 64-byte load in each tile for eligibility,
plus an upper count of the seeded polynomial work. The exactness
and future instruction audit apply regardless of nominal eligibility.

## F9 decision and F10 tests, 04:33 UTC

[Ranking and misses](ORDINALS.md). 17/46 pass the paper screen.
Select **O128k8s4X** (O4) and **F128k8s4X** (F4h). Weaker prices
+0.338 and +0.322 ms satisfy the forecast. No stressed wins.
Original tape edged fixed heads, missing the direct-first prior.
A 4-byte scale charges a smaller packed view and fewer crowded sets
than 8-byte cells. The third candidate, A, needs a larger live
footprint, so use the first two. No implementation of either yet.

**F10 forecast.** Exact acceptance on each of 431 blocks and
its four copies, all structured errors and sizes as before, and
all external checks. Use the same stock direct pool and public
entry, per-block bytewise CRC and reference, redzones and forced
scalar, all 425 cases plus new boundary tests, matched AOT and
portable D/J at the pinned compiler. No unsafe changes. Keep
original literal slots 0..255 in the stock fallback table, with
canonical width-one copies at 512..767. Use a zero-width token
at 256 after all edits. No duplicate raw ID when rollback is
possible. Validate redirects and stop-limited retries before
accepting any speed evidence.

Expect the strict path on exactly 113/117 training Programs,
1,199,221 complete groups, 243,954 exact shorts, 21,043 exact
LONGs, 198,622 actions omitting 55,287,560 bytes. Expect >90%
admission on the Wikidata holdout and >35% read and product
savings in each half. Retain c07 and c06 for regression checks.
For new c05 predict 320–425 blocks, 75–100% Programs, fewer
than 50% of those admitted to the strict arm, and <12% overall
read reduction. Pre-register all numbers before viewing c05.
Use F8a guard algebra on held and external data for comparison
even if coverage is zero. Do not use external losses in place of
a Wikidata decision.

Expect both uninstrumented eight-short loops to take 67–73
instructions, ≤2 stack references, and 8 actual stores. Expect
no calls in grouped continuation, ≤60 instructions for the
regular 17–128 exit (first in group), 26–29 per regular CRC
step with all four shuffles, and 58–78 for a jump in both layouts.
F4h should remove the first source-address dependency. No
hardware measurement until the independent reviewed path.

**Rule.** Any disagreement in bytes, CRC, route or error stops
that implementation for diagnosis. Use real support and charges
on each half. Reprice the F9 ledger with no bonus below forecast,
paying instruction excess above each layout's 68/70 short cycle,
27 per regular step, 65 per jump. Charge the grouped small exit
above the longer of the two stock routes plus the 3 early-exit
and 6 view instructions and its own F9 address charge. Examine
continuations separately, including repeated per-64 work. Pay
excess producer, storage and exit costs if present. Require no
ordinary continuation call or short-group call, and no unexpected
dispatch. Require >0 margin on each Wikidata half and layout and
≥20% total CRC output load and product savings per half. The
matched static comparison cannot itself authorize a portable
default change. For a survivor resolve deployable dispatch, guard
parity and independent review before a single paired i9 attempt.

### F10a first predicates, 04:43 UTC

Committed choices built from d144876f9. Candidate code and tests in
wire.py, ordinal_*.rs and vector_fold.rs. First static O4 D passed
452 exact synthetic assignments and the live edit and rollback
fixtures. Stream comparisons are running. c05 control has **462
blocks, above 320–425**, 387 Programs (83.77%, within forecast),
348,300,000 bytes and identical witnesses in all four control
builds. The strict bound predicts 106/116 Programs on held,
1/358 on c07, 8/368 on c06, and 6/387 on c05. Compute actual
admission and all error comparisons before deciding. At 04:34
the live brief confirmed ownership and no open flags.

First unobserved static O4 D inspection. The eight short path
takes 68 instructions with zero stack references. The first
small LONG exit takes 52. Only a clipped terminal continuation
can reach the library copy. Six YMM stores take 96 instructions
with two token loads including the original fetch,
and no call. CRC cycles are 27/28 regular and 69 at the jump,
each with four vector shuffles and no scalar swaps. F7's
instruction-level failures are corrected on that build.

The producer looks expensive. On this build the band loop takes
13 instructions against 6 paid. A short insertion visits an
allocator capacity test and checks the sizes of all three vectors
even on the shortest path. Use the following conservative way to
account for the excess in the full matrix. Keep the shortest
feasible regular insertion with no calls and the shortest suffix
insertion. In the per-slot estimate grant the already-budgeted
ordinal, cursor, two-byte map zeroing, hot transfer and both
payload copies. Charge only excess issue after these allowances.
Charge the band excess separately. Keep the actual 256 additional
ordinary literal slots per block. Account for the two-byte length
field of each fixed head. Account for all the formation cost on
non-qualifying blocks, preserving the original CRC and speller
cost in place. Retain both an optimistic subtotal before producer
corrections and the revised estimate.

At the continuation give the incumbent 61/62 instructions plus
seven per additional 64 and seven more at exact multiples. Grant
the F9 early exit, view, source address, continuation limits and
a full ticket charge before counting excess instructions. Use
the routed counts for one through four more quanta, extending
by the actual two-quantum recurring loop. Never count the short
transfer to the marker that assumes zero additional groups on a
selected word. That predicate is impossible. Keep the shortest
regular CRC step, as in F7. Record other choices as uncertainty.
No changes to decisions based on the disassembly of D alone.

## F10b first full charges, F11 current control, 04:50 UTC

All four F10 unobserved binaries are complete. [Release paths](results/f10/routes.json)
have 68/71 instructions with no stack reference per eight shorts.
Regular 17–128 is 52/57 in O4 and 46/49 in F4h. The first additional
group takes 96/104 and 94/100, the next pair adds 12/13 on O4,
12/12 on F4h. Only the clipped path calls memcpy. All four CRC
cores have 27/28 regular and 69 D or 72 J at jumps. F10's
instruction forecasts hold. But both [producer loops](results/f10/producer.json)
take at least 56/57 instructions per short insertion, 34/36 per
LONG insertion and 13 per band. No allocation is included in those
counts. F9 granted six per band and only a cursor, five instructions
and transfer costs for each insertion.

**O4 fails.** [First accounting](results/f10/first-O4.json) corrects
the +0.338 weaker training forecast to +0.036 after the kernel,
−0.475 after publishing the dictionary. Held +0.124 becomes −0.194
then −0.760. All first O4 counts, errors and x4 bytes passed.
Every predicted support bit matches, with 39.36% held output
reads and 37.05% products saved. c05 spent the producer for six
qualifying Programs with 0.441% overall read savings. Finish both
matrices including F4h. No hardware run of O4.

**Upstream.** #4027 is now 1e842bc17d6df7b4390ad546ab805a904e9376f2.
The new settled-ranks default adds a reader and recycled-buffer path.
decode_parallel's rank-producing branch now calls try_front with
short=false. It still reaches the same Program and CRC source.
Continue as one investigation. Do not move a frozen binary comparison
to the new head. Recheck the control before using it for later tests.

**F11 tests.** Use a fresh archive of 1e842bc17. Repeat F0 census
and unobserved release disassembly D and J. Forecast every prior row
and trace byte identical on Wikidata, c07, c06 and c05. Expect the
short path length to stay 11 and the ordinary 64-byte step to stay
within 26–30 instructions. Check exact blocks, bytewise CRC, pool
and public as in F0. A difference needs an explanation or a new
price baseline. No timing or test of a different service.

Add a safe diagnostic at the flat seal only. Count available upper
bounds on the sparse forward wire from the number of allocated
nodes, retained ranks, sealed bands and actual inserted IDs. Include
raw edit headroom, live width-class occupancy and the last legal
full 16-byte short store in 4-byte cells. For the first 117 only,
count the effect of leaving three spare cells in each width class
to make every seal write fixed-size. Count the 16-byte blocks,
seams and actual 13-byte windows in selected raw LONGs at 65 and
129. Verify every earlier seal flag against direct equality. A
potential preconditioned seed formed from those same bytes must
avoid both a second dictionary CRC scan and its scalar tail. This
is input to the next price list, not building another decoder yet.

**Forecast and rule.** The crude bound of all allocated nodes
plus 256 band splits will fit at most 50% of training Programs
after reserving 8,704 IDs. The true band bound will fit ≥95%.
The three-cell guard and every raw edit should retain at least
110 of the 113 strict blocks. Entries >128 account for 60–85%
of the actual 13-byte windows and >50% of the unique LONG bytes.
Fewer than 10% of those entries stop that scan on an interior
quartet. Require the exact flag equality for every raw LONG.
Keep held and external data out of the next choice. Reserve c04
for the next pair. Price ≥20 formulations and freeze before code.

## F10c second stop and F11a joint seal inputs, 04:59 UTC

[Both price corrections](WIRE.md). The static F4h implementation
does remove the first dependency on 17–128 words and saves six
instructions against O4 D on them. Its weaker price still turns
+0.322 into +0.082 then −0.421 ms on training. Held +0.103 becomes
−0.149 then −0.715. **Stop F4h too.** No i9 spend. The O4 final
matrix reproduced the first work file including every case,
all x4 rows and all c05 rows. F4h first x4 passed. Its remaining
correctness work is independent of the price decision.

F11 D preliminary. Every old decision, counter and trace byte
matched on all four corpora at 1e842bc17. All three normalized
release paths matched the starting pin. Default CRC takes 31
instructions rather than 26–30. The 27-instruction AOT control
is specific to AOT. An upper bound from allocated nodes works
much more often than forecast, 113 of 117 rather than ≤50%.
On its own the full-store reserve preserves 113 strict bindings.
The seal oracle agrees over 30,691 raw LONGs on training.
Await independent layout counts before relying on this census.

**F11a question.** Combine the allocated-node and full-store
proofs, without a second dictionary pass. Compare a preflight
against the native reserved stop, and a u16 preflight with a
stock re-seal on exceeding the actual stop. No guard based on
a sample maximum. Compare 4-, 8- and 16-code groups and different
destination thresholds with the original 4,224-byte threshold.
In particular require the final 4,096 bytes plus the **maximum
rounded word of the actual dictionary**, known at seal or final
edit. A smaller reservation can require a separate terminal
copy decision on every continuation, leaving the spilled memcpy
path that contributed to the F10 frame. Count incidence of the
exact terminal clips, continuation quanta, live table storage,
all raw flags, seed, wasted preparation and edit costs. Include
the guard for width-zero aliases and actual bytes, not just IDs.

**Forecast.** On training both guards leave ≥109 strict bindings.
At least 100 Programs have a maximum rounded LONG of ≤4,096 B.
The dynamic bound loses ≤1.0% of eligible shorts compared with
the fixed 4,224 test. It eliminates every clipped continuation,
saving a separate predicate and a potential call. At most 0.20%
of selected actions actually need a clip with the original bound.
The strict plus u16 preflight will preserve every eligible group
and short count from O4 with the original threshold. Any extra
work on nonqualifying Programs remains chargeable.

**Rule.** Price only after both layouts agree on current stock and
the operation counts. Use the measured F10 code sizes for unchanged
components. Compare at least twenty choices including joint vector
flag and inverse seed, pass-free seal and clipped-tail removal, as
well as keeping the ordinary CRC. A result that relies on changing
production ISA flags needs a matching control and a deployable plan.
Keep the held set and c04 out of selection. Same hard requirement
for a shared spelling decision and a removed scan. First test the
selected two or three, then screen the whole path on Wikidata.

## F10d closure, F11 results and F12 paper protocol, 05:07 UTC

All eight F10 builds complete. The [full receipts](WIRE.md#final-matrix)
agree. F11 and F11a are [now checked in both layouts](SEAL.md). The
joint guard counts land within forecast. The native preflight admits
113 blocks by itself, much better than expected. Stock code generation
matches the first pin, including the missed 31-instruction CRC cycle.
The next work uses the new 1e842bc17 pin.

**F12 question.** Compare direct assignment in the existing seal,
including a single scan which produces both interior-quartet flags
and the inverse seed for the word. A preconditioned 16-byte term
at offset j only needs the fixed powers for j+16. This can avoid
the 64–127 scalar bytes per entry debited against F10. The final
length of a LONG is already known before the first vector. The edit
path must use the final bytes of every changed word. Try both the
original tape and a head slab. Charge the preflight on all Programs
and actual raw attempts on every attempted seal. Pay for full
ordinary slots, duplicated packed payloads, edits and cold tables.
Control the CRC step change with a matched AOT comparison and
ordinary portable correctness witnesses. No credit for changing
the target features.

**Forecast and rule.** Compare at least twenty choices on the F11a
training ledger alone. Include retaining ordinary CRC, keeping
the existing seed, separate weighted seeds, fused flag and seed
construction, and bounds on admission, group size and destination
extent. Include a non-sparse alternative if it can preserve exact
width at all. Use the measured instruction counts of unchanged
F10 components. Cap a speculative saving for dropping the clipped
continuation at eight instructions on first entry and no savings on
later pairs. Same rates and stress as F9. Forecast a top weaker
layout of +0.20 to +0.85 modelled x4 wall-ms, with the joint
flag/seed in the top four and k=8 preferred. Include all eligible
bytes and all charged work. The qualifying mechanism must remove a
real spelling choice and a settlement scan with ≥20% fewer output
reads and multiplies and a positive central price in D and J. Order
by the weaker price, preferring distinct mechanisms when alternatives
are within 0.10 ms. Choose two or three qualified options only, commit
before build, freeze another explicit forecast before checking the
build. No inference of physical speed. The held Programs, external
fixtures and new c04 remain outside ranking.

### F12 charges fixed, 05:10 UTC

[Price script](seal_prices.py) before ranking. Forty-four options.
The fixed-store cursor receives 19 incremental instructions over
an ordinary insert, two per band for the mode and six per unique
LONG for setup. Charge 13 per weighted vector plus a full key read,
one shuffle per partial and 36 instructions plus four clocks at
finish. The shared scan removes 13 instructions per **observed**
SWAR window, adds ten and a 16-byte load per equality vector plus
28 per word. Count the final high reduction as one extra product.
The dense comparison keeps the original IDs and adds a table read
at every grouped code. It receives the same coverage as the u16
preflight for a matched comparison. The four-program deficit is
from width occupancy. The applied excess over the control is
pooled over continuations and floored at zero. Pairs retain F10
counts and the first continuation is charged at most eight fewer.

## F12 result and F13 freeze, 05:11 UTC

[Prices and selection](DIRECT.md). Build only FIUW8, FWUW8 and
OIUW8, in this order of priority. The +0.494 weaker layout
prediction is within range. The joint flag scan contributes only
+0.014 ms to that result over a separate weighted seed. The two
head representations differ by 0.045 ms in J. No stressed pass.

**Exactness.** Use new master 1e842bc17 in immutable scratch.
For all three require every block of Wikidata x1 and x4, first
117 and held 116 by Program, c07, c06, c05 and fresh c04.
Forecast 340–480 blocks of c04 and <20% fast admission there.
Require public and forced ten-worker, scalar and checked CRC
equality, every malformed and budget result against the prior
425 cases, same accepted Program set and exact output. Include
all 64 residues, synthetic boundary canaries and capacity retries.
Add a separate oracle for the weighted seed including the last
one-byte partial, interior quartets crossing vectors and the
quartet ending exactly at the last character. Any discrepancy
is a failure until independently identified and retested. Use
the AOT matched pair and portable witness in D and J. No stored
index or change in the production tree. No new unsafe code.

**Forecast.** Reproduce all u16 whole8 counts on training including
113 strict, 1,198,190 groups, 11,250,248 grouped shorts and
193,751 grouped actions. The complete count includes the exact
tails as well. All three save 43–46% of reads and 40–43% of
products, held at least 35% and 32%. Predict 7.5k–8.5k raw
selected words in the shared scan. Expect 68–72 instructions
on eight shorts with no spills, no memcpy on any grouped
continuation, at most 96 on the first extra 64 bytes in D and
100 in J. Forecast a 27–29 instruction regular CRC group, a
65–74 instruction jump and ≤28 instructions per full 16-byte
vector in the shared seed. Forecast ≤25 extra instructions for
direct short assignment over ordinary short insertion. Check
actual release layout before updating any prices.

**Screen.** Correct for the compiled paths on both layouts
against a matched current control. Credit no extra improvement for
doing better than budget on an individual path. Keep the measured
producer debits, retries and cold work. Require exact results,
≥20% fewer reads and multiplications in both Wikidata partitions
and central savings after charges on both partitions and layouts.
Forecast the best held weaker layout between −0.20 and +0.25 ms.
A passing static screen is only a candidate for the next gate.
Before i9 require an ordinary deployable dispatch or an accepted
transfer control, exact pins, green review and one frozen attempt.

## F13a implementation and first witness, 05:24 UTC

[Construction and inverse-seed proof](MOMENT.md). The assembly
script initially looked for an Ok return in an Option function.
Corrected that anchor to Some before compiling. No mechanism or
selection change. The first [unobserved D build](results/f13/first.json)
has 68 instructions with zero spills for eight shorts, 48 for
17–128, 96 with 15 stack references for 129–191. There is no
memcpy reachable in the grouped continuation. **The eight-instruction
saving used for the continuation missed** even though 96 is just
within the standalone forecast. F4h D previously took 94. Four-lane
CRC is 27 on the regular cycle, 69 on a jump. The seed loop is 23
instructions per vector combined or nine when only computing the
CRC product. Stock is 27 per 64 bytes with the matched AOT flags.

Every length 129 through 16,384 passed the [polynomial and flag
oracles](results/f13/deep-aot.txt) on the first AOT D verifier.
Run that binary with `deep`. The two D verifiers passed the
capacity, class-containment, canary and page cases. The [first
Wikidata rows](results/f13/first-work.json) on FIUW8 AOT D have
all predicted training counts. Read and multiply savings are
44.43 / 41.29% training and 39.36 / 36.01% held. No unobserved
seal on any earlier non-Program block. Both c04 references contain
462 blocks and 374 Programs. The upstream docs change 063bd06ee
has no source, manifest, lockfile or compiler difference from this
pin. All remaining verifier and layout work continues.

**Next.** Audit the actual band loop against its control for
literal, short with and without SWAR, and LONG handling. Count
the full repeat including node advance on the common no-growth,
no-quartet insertion. Price on the original ledger, including
waste and excess over the frozen counts, and keep case failures
visible. Recheck the deployable ISA path before promotion.

## F13b first positive screen and next checks, 05:32 UTC

FIUW8 has the first positive central result after the full
static charges. The matched control and FIUW8 in [D and J](results/f13/FI-routes.json)
share the release flags and lock. [Producer](results/f13/FI-producer.json),
[corrected cost](results/f13/FI-prices.json) and [D verification](results/f13/FI-D.txt).
All 425 case records match on both D builds. The [two independent
arithmetic paths](results/f13/deep-portable.txt) agree with the
bytewise oracle on the whole length range. The first J eight shorts
are 71 instructions with no spills. The continuation takes 100 and
has 15 stack references, again no memcpy. Ordinary short insertion
adds 22/25 instructions. For widths ≥5 the increase is 24/28,
missing the J ≤25 forecast. The separate debits use the actual
53,751 and 58,826 short SWAR calls on training and held.

D and J prices in estimated x4 ms saved, after all corrections.
Training +0.646 / +0.396. Held +0.430 / +0.188. The held lower
figure is within the −0.20 to +0.25 forecast. Stress loses 1.371
ms in held J. There is no clock evidence of a speedup. The
[complete D counts](results/f13/FI-D-work.json) put c04 admission
at 14/374 (in range) and its product drop at 0.43%. c07, c06
and c05 have **more** products, 0.85 / 0.33 / 0.69%, from raw
preparation on later disqualified blocks. Keep these as external
checks and apply the standing asymmetric price rule.

**Next.** Finish both verification matrices and the identical
cost correction for FWUW8 and OIUW8. Of the survivors take the
largest corrected weaker-layout training saving for a single
reviewed physical comparison. Break ties to 0.01 ms in favor of
the smaller live footprint and then fewer speculative products.
Reject a candidate on any failed oracle or unresolved inapplicable
route. No selection by the held margin or by a guard corpus.
Use independent dispatch and memory checks. Also run the existing
library and decode tests, including malformed and adversarial
cases. Forecast no new failures. Investigate all failures before
making an eligibility decision.

**F14 planning inputs.** Use the exact released x4 archive from
the 0.5.38 History readback, pin be7249100de. Recompute the
10-thread, unrestricted API median (expect 125.8 ±0.1 ms) and
the variability of within-round ratios. Forecast 1.5–4.0% log
standard deviation on those twelve existing pairs. Use only
to size the comparison and forecast resolution. Retain the
10-thread fresh whole output and separate total process wall.
Both layouts, exact default control and matched flags. Payloads
must be prepared outside timing. A branch-local comparison with
neither production edits nor new unsafe code, reviewed once and
run only via the standard gates. No peer launch.

## F14 archive readback and harness requirements, 05:36 UTC

[Archived tag comparison](results/f14/resolution.json) computed
by [resolution.py](resolution.py). Twelve unrestricted x4 10T
pairs reproduce 125.7675 ms median 0.5.38 call and 231.7 ms
median whole-process wall. API log ratio standard deviation
2.494% is inside forecast. A 48-round comparison has rough
0.71% half width at that variance under independent sampling.
That can distinguish a material gain or loss, not necessarily
the small positive central forecast. No claim of equivalence
from a confidence interval containing one.

**F14 harness and parity freeze.** Use the repository's unmodified
`examples/ab.rs` arm `mibz2-whole` from the tested source pin.
Six external builds, three per layout. Untouched stock with
ordinary flags, stock with the additional locked research
dependency and static ISA flags, and the selected contender
with identical static flags and lock. Same 10 threads and CPU
affinity, all online CPUs allowed. No timed command or executable
child on this workspace. Build, validate the parser, stage and
hash inputs, verify bytes independently, extract instruction
cycles and carry their digests and compressed disassembly check
beside each child's existing JSON fields. One joined x4 input
prepared and verified outside the measurement. Guard x1 and text
and retain a random control. Use 48 measured rounds balanced
over six labels, two cooperative batches sharing one attempt.
No tag, execution or activation without exact independent review,
a green pin and a queue grant. Finish the comparison registration
after resolving the three-way selection. Use a new path only for
a distinct experiment.

**Predictions.** Each ordinary control retains the eleven-op
short and 31-op CLMUL group. Matched controls retain eleven and
27, with eight carryless products and AVX2 copies in both
layouts. The candidate retains 68–73 for eight shorts, zero
short-cycle spills, 27–30 regular and ≤77 on the jump. Require
the ISA, action, grouped stores, proper unmodified timer and
byte identity, not a particular number of padding instructions.
Reject mismatched effective feature sets or missing CLMUL/AVX
on any matched code path. Recheck a price if the harness build
exceeds the charged code paths. Guard against a switch back to
in-loop memcpy. Test that the scorer rejects incomplete, altered
and inconsistent fixture grids without feeding it new wall data.

## F13c exact cross-check and F14 preparation, 05:44 UTC

The first contender now clears the exact gates in all four
builds. The [build and check log](results/f13/verified-FIUW8.txt)
covers D, J, portable and statically enabled features. All four
`exact.txt` SHA-256 digests are
`7c7ca563de4572dc257d3f16904f7744b8e55c49aa1cc77a044d967db1679804`.
`direct_checks.py --arm FIUW8` returned byte-identical JSON
to [the original D accounting](results/f13/FI-D-work.json).
That checks work by block vs F11 and all four builds vs each
other, four exact repetitions, the switches to the ordinary path
and 425 individual case records. The fully linked uninstrumented
drivers for all three designs have archived [copy and fold
paths](results/f13/routes.json) and [producer
paths](results/f13/producer.json). Finish the other two exact
matrices and select on the frozen training rule.

The [released pair audit](results/f14/resolution.json) is
reproducible with `resolution.py` against the named history
commit. [assemble.py](i9/assemble.py) stages the exact `ab`
source for F14. [parity.py](i9/parity.py) extracts the paths
from that executable, validates opcodes, then compresses the
instructions for inclusion in the measurement record. First
tested the extractor on the D drivers. It recovered 31/27
for plain/matched and 27, 28, 69 for the first contender.
These driver checks cannot substitute for the actual `ab`
audit. The unmodified harness controls are compiling. There
is no hardware result yet.

## F13d and F14a, 06:03 UTC

[FWUW8](results/f13/verified-FWUW8.txt) passes all four matrices,
including the final 425 cases. All four `exact.txt` digests are
`397e75bf09066138b5660436a34f8f862b95b77e06191f96d622ca5415c983cd`.
[Work](results/f13/FW-work.json) matches per block and build.
Training reads fall 44.43% and products 41.32%, held 39.36%
and 36.15%. Computing the seed once admission is final avoids
the speculative product loss even on c07/c06/c05/c04. Each
of those saves just 0.13–1.32% of products. On Wikidata the
extra literal path costs four/six instructions over control and
the J SWAR path costs 26, missing the ≤25 forecast by one.
[Corrected projections](results/f13/FW-prices.json) give
+0.600 / +0.345 training and +0.389 / +0.141 held, in x4 ms.
This ranks below FIUW8 under the frozen rule.

**A harness correction.** The F14 plan for attaching machine
code to child fields assumed `measure_batch`'s raw JSON was
published. It is projected to `samples` and `machine` by
`cooperative.measure`. No measured child was run. Keep
the unmodified timing record. Pin a thin [ab front-end](i9/controller.py)
which adds every executable's own paths to the archived
`machine.env.sq_builds`. Include that key in the regime equality
test. Pin the [child wrapper](i9/child.sh) too. A single
`env --facts` per batch prepares all labels and the x4 file.
The measured grid goes to the original plain-D `ab run` unchanged.
No runner or production modifications. Recomputed the SHA-256 of
four successive raw outputs independently. Require
`02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`
per arm before every settle. Require output length on every
child, and the expected 64-bit output hash for every file
in the final bundle. The released x4 history confirms that
`last_byte_s` is absent from all 12 new-arm records. Require
the three real whole-output spans.

**Counter prediction, before the attempt.** Request the inherited
instruction counter on the one validation call per label per
batch with SHA-256 enabled. No times from that call enter the
comparison. Predict fewer total instructions in the matched-ISA
trial in each layout in each batch. The counter includes read and
verification and is too broad for attribution to one stage. Save
the counts, scope and availability separately. No inference from
a multiplexed, missing or incomparable count, and no use of this
sign test as a wall-time decision.

**Pilot.** All three [actual D binaries](results/f14/D-proof.json)
validate. Plain 11/31 and matched 11/27 as forecast. FIUW8 has
68 with no stack memory for the eight shorts, 27/28 for the
regular fold and 69 on a jump. All copy, seed, producer and CRC
widths match the priced driver. Building the leading design in
parallel with OIUW8 verification is only a readiness step.
`test_protocol.py Cache` passed, including a deliberately damaged
join of the correct size, corrupt cache and preflight failures.
The scorer correctly rejected an incomplete grid and altered
fixtures in a synthetic pilot with D-derived dummy J metadata.
Repeat with the real J disassembly and all cases. Finish the
last contender, inspect the library tests and freeze the final
measurement protocol before seeking review.

## F14b resource plan and test exception, 06:07 UTC

The J-verification work is still live. The D OIUW8 x1 census
let us apply the committed price rule to the remaining training
rows. OIUW8 projects +0.616 / +0.351 ms, below FIUW8 on the
selection criterion. It does not change the three-way ranking.
Do not use that for a physical claim.

`parallel::plan_tests::the_policy_here` failed while testing
FIUW8. The machine permits five CPUs in its affinity but a
four-CPU quota. The untouched test compares the physical core
count with quota-limited `available_parallelism` and reports
"5 cores of 4 CPUs". It passed on the identical binary with
`taskset --cpu-list 0-3`. The parallel module is byte-identical
to 1e842bc17. Expect the stock test to reproduce that one failure
and pass with quota-matched affinity. Verify independently,
keep the first result and run the full tests in the matched
affinity. The ignored x4 acceptance test with
`MIBZ2_X4_EXPECT_PROGRAMS=932` passed on FIUW8. This test compares
the deferred route to the bypass via the public function.

**Before capacity accounting.** Compare logical additional
storage to the original edited dictionary, block by block.
Count the spare 17-byte entries plus 34,832 packed bytes, all
130-byte heads (including obsolete edit slots), the 111-byte
pad and the tile action buffer. Use the maximum across every
Wikidata worker-buffer allocation as a conservative bound for
a 40-item window, ten finish jobs and ten decoders, separating
stack work and rare dense rollback buffers. Predict 180–235 KiB
median and <320 KiB peak extra logical storage per successful
Wikidata Program, below 20 MiB across the pool before spare
capacity and cold scratch. Report misses and actual operand
bounds even if a prediction misses. This cannot bound RSS by
itself. Weigh peak RSS under the standing rule. Receipt validity
also needs unmodified public API use and a true matched code
path on each side.

**F14b result.** [Logical byte counts](results/f14/capacity.json)
for FIUW8 give a median 200,646 B (196 KiB) and maximum
234,264 B (229 KiB) across the 219 active programs. Adding
the maxima of separate components in *every* allowed live slot
gives 14,081,840 B (13.43 MiB). All three forecasts hold.
For arbitrary legal blocks SLOTS+suffix is capped by 65,535.
The fixed head vector can request as much as 7,388,030 B.
Its reservation can fail, in which case the already computed
program keeps the original emitter. See also the bounds on
recovery arrays. These are substantial worst-case operands.

**Capacity check.** Reproduce just the vector operations in the
pinned standard library on the observed Wikidata shapes. Use
new vectors and one serial reusable pair as two sensitivities.
No decoder, clock or allocation-time measurement. Account for
the initial reserve, resize then slot pushes, packed resize and
exact head reserve. Check the original seal and the direct
seal. Require the known logical lengths at every step. Forecast
a fresh maximum of 17,408 entries in the direct slots and at most
4,096 for stock, a median added reserve of 265–360 KiB and a
pool projection <24 MiB before cold rollback. Do not confuse
that counterfactual with the actual queue interleaving. A miss
changes the recorded memory risk, never the measured gate.

**Vector result, 06:14 UTC.** [reserve.py](i9/reserve.py) feeds
the actual final shapes through [the same sequence of safe
vector operations](i9/reserve.rs) on fresh and serially reused
storage. [Capacity](results/f14/reserve.json) is 17,408 slots vs
up to 4,096 for the original. Fresh and serial extra medians are
334,562 and 333,806 B. Combining independent maxima per slot
gives 21,438,080 B (20.44 MiB) over the pool under that vector
model. The three predictions hold. The first suffix push doubles
the 8,704-element prefix. Some of this is reserved and untouched.
There is no evidence of the actual peak RSS yet.

The J trial `ab` matches the F13 J driver, including 71 on
shorts, 27/28 regular, 72 jump, 9 isolated and 23 joint per
seed vector. J plain is 11/31. Await the final matched control.

## F15 prospective census while reviews are prepared, 06:15 UTC

Next question within this investigation: the final code already
has both a width and a position. Can that also certify a
*whole group* without a decision or downstream table load at
each character? Cheap exits, no new representation on the chase,
and preserving the skipped CRC work remain constraints.

Search with `frontier.py evidence --ref a60552acc` on spelling
mask, short prefix, spelling group, length class, fixed width,
spelling unroll, SWAR spelling, packed code, width dispatch,
lane mask, word prefix, short run. In particular:

* [The A6b four-lane result](../../../docs/journal/2026-11-27-explore/direct-literal-4lane-emit.md)
  found 44.59% all literal over **unrelated lanes** and lost
  12.6–23.5%. A classification inside the chase disturbed
  in-flight dependent loads. Do not try another such branch.
* [Hot-loop chain spelling](../../../docs/journal/2026-12-19-hot-loop-chain-spelling.md)
  and dead-ends rows 210–213 retired the variable-trip mask
  walk, four-code LONG lookahead and two-lane SSE2 variant.
  No variable-length mask walk here. Our new facts are the
  **edited** ordered u16 stream, an address encoding width,
  a destination interval already proved for the whole page and
  a CRC action for the exceptional visit. No per-visit edits
  in the chase, separate filter tape or new prefetch.
* Directly eliminating the narrowing instructions needs no new
  classifier. A starting offset truncated **once** to u16 plus
  eight 16-byte advances fits in the current 65,664-byte view.
  It must agree on exact starts and never narrow an already
  wrapped offset. Keep the previous whole-page bound at entry.

**Count before pricing.** Use the existing training traces and
F13 checks, both layouts. No new decoder implementation yet.
Require the exact 113-block qualification and F13 full-group,
exception, exact-tail and selected counts at eight codes. Count
groups wholly literal (`raw id < 256`), wholly width one with
late aliasing, first and repeat occurrences, and the class-16
exceptions to a high-bits-only test, for widths 2, 4, 8, 16,
32. Report ordered transitions as facts, never as predicted
hardware misses. Measure the gaps between emitted CRC jumps
by tile and count exact adjacency. The new code must not need
a second visit to find long-run boundaries.

**Forecast and decision.** At k=8 predict 38–73% of complete
groups literal, at least 20% of *all* tests including early
exceptions successful, over half their successes after a
previous full group. Expect <2% more successes from width-one
edits. At least 85% of short visits in eight-way grouping should
avoid an extra narrowing with a once-per-group proof. Expect
<20% zero and >30% under 64 bytes in the jump gaps. If literal
success is under 20%, charge the failed classifier anyway,
test a narrower deployment on paper and require a positive
incremental price before building. If either held or training
loses the skipped-CRC threshold, the candidate does not advance.
Only costed changes after a new committed list, preserving the
single F14 physical attempt.

## F15 training counts and forecast for group selection, 06:27 UTC

The [count](results/f15/train.json) agrees across D and J on the
113 active Programs. The first assertion on tile calls caught an
unconditional final empty call on block 57 after the last page
already crossed the CRC threshold. Count that separately. No
new decoder code. [Counter](ordered_groups.py).

* 685,636 of 1,198,190 full eight-code groups are all literals
  (57.22%). Across 1,974,851 tests, including 776,661 exits,
  34.72% succeed. 599,242 successes follow an earlier full group
  (87.4%). Including edited one-byte words adds just 48 successes.
  Of 12,302,408 visits 10,084,645 are raw literals. Testing their
  high bytes for 2 after the direct assignment distinguishes
  them from edited width-one codes (high byte 3).
* A group offset proof could spare 9,575,347 of 11,250,248
  current narrowings (85.11%). 11,405 groups contain a short
  width 16, so a top-three-bits test for any LONG over-detects
  exactly this often. It cannot replace the exact threshold.
* Of the 195,580 action pairs strictly inside a tile, 16,971
  (8.68%) are adjacent. 47,754 (24.42%) have gaps below 64.
  The latter **misses** the >30% forecast. Keep the gap work
  in every price. Any adjacency shortcut needs to recover the
  test even on >90% failures.

**F15b.** Before pricing, count actual transitions at the filtered
test sites and check how often an initial four-code literal test
would permit a second one on the rest of an eight-code group.
Expect transitions between 25% and 50% on repeated eight-code
tests and 45–80% of initial four-code matches to extend to
eight. Also count the cases length sixteen specifically excludes
from a below-sixteen test and whether one literal group predicts
another in the same run. Expect ≥55% hits following a literal
group. These are opportunities, with a separate price for an
assumed miss, never observations of a predictor. No held look
at these opportunities until the new ranking is fixed.

## F13e, F14c and F15b, 06:37 UTC

**All four builds of all three F13 designs agree.** See
[MOMENT](MOMENT.md) for the exact references and actual debits,
[full counts](results/f13/work.json), [OI verification](results/f13/verified-OIUW8.txt)
and [full prices](results/f13/prices.json). The O first extension
misses the 96/100 ceiling at 99/104. Its central D/J savings in
modelled x4 ms are +0.616/+0.351 on training and +0.407/+0.150
on held. FIUW8 remains selected by training. No held selection.
The six compiled harness paths agree with expectations. [Frozen
signatures](i9/frozen.json), [proof including disassembly](results/f14/proof.json)
and [no changes](results/f14/changes.json) vs the priced drivers
where flags are matched. Running Cargo metadata inside an ordinary
checkout's target directory reproduced all six separate source
digests with their isolated workspace roots. No further debit.

**Topology.** Untouched 1e842bc17 and the FIUW8 test binary both
fail `parallel::plan_tests::the_policy_here` with five visible cores
and four CPUs of quota. With affinity 0–3 both pass. No topology
changes. FI had 351 other default passes and seven ignored. The
separate decode suite passed all 14 with matched affinity. The
ignored x4 acceptance test, with the expected count set to 932,
passes both FI and FW against bypass, 838,800,784 bytes. Retain the
full rerun and remaining suites as corroboration when they finish.

**Review protocol.** The [frozen rule](i9/README.md) expands the
F14 forecast and the scope of the single attempt. Classified as a
transfer comparison only. Compare the matched-feature builds on
10 threads. Current master at a60552acc includes the candidate's
exact base inputs. The reviewed branch needs an actual dry run
with all six labels and the full grid. The first full argument
parser accepted them, with `ab validate run` and no actual
benchmark calls. A trailing shell delimiter was incorrectly
redirected on the first invocation and failed after acceptance.
Repaired the invocation and confirmed clean exit. Replaced a
nonessential jq dependency in the child with standard Python
and retested the wrapper including malformed records. Eight
deterministic protocol tests pass. They use stand-ins and fixture
records. Keep the worktree's real ab binaries on validation only.

Per [OPERATIONS](../../../frontier/OPERATIONS.md#recipe-validation-keys-reuse-and-the-daily-check)
and [earlier admission failure](../../../frontier/deltas/2026-12-23-i9-path-and-deferred-ci.md)
a review pin for a new measure recipe needs its validator and its
own matching row on that branch. This is a validation input for
the exact-head PR. No action on the actual default-branch queue
before the independent, green, exact reviewed pin and a separate
logical append grant. No exploratory lane, production merge or
release. Keep this branch advancing separately from that pin.

**F15b.** [Extra counts](results/f15/second.json) reproduce all
earlier counts. Of 1,156,108 repeated tests per training subset,
423,203 change outcomes (36.61%). 685,636/895,486 four-literal
prefixes extend to eight (76.57%). 417,118/661,625 after a
literal group are themselves entirely literal (63.04%). All three
are in range. 11,405 complete groups contain at least one 16-byte
word. No new decoder built. Next, price incremental and total costs
separately for each new change and allow a no-classifier control.

## F14 registration and F16 comparison terms, 06:45 UTC

The review source is cc72fecad8c00cb0d13c15f37cb7e8a85010cfcf and
the registration head is 2622ecdb078cb9ca929df0aae9b64ebec7b879c0.
[PR #4101](https://github.com/lmmx/mibz2/pull/4101),
`research/settled-word-quanta-i9`, registration
`d5cdca5726075504060da1e47421f2d9d2a2ece86f931b0790587d340b47ea49`.
Requested the checks for this exact head. The local recipe validator
uses the six already compiled binaries and verifies their receipts.
The first strace invocation was blocked by the sandbox. The same
check with tracing enabled passed with no uncovered reads. The key
is `2d69907b6aa71db3eccb9701e2950675513d6a5fdf9c8ce9a088bdf1bee9f0bc`.
The queue's 12 tests pass. The validation-only branch has one
non-dispatching row. No new default-branch row, grant, tag or attempt.
Check independent review and CI before any grant. Keep this research
branch separate and do not reselect after F14 starts.

**F16 terms.** Price the next changes as increments over F13 FIUW8
on training only. Include the existing code and setup charges for
that design exactly and audit the no-change row back to F13. Model
a new group size by the F12 grouping rule, same first-extension
logic and actual per-path costs from F13 where the code shape is
unchanged. Extra alignment, loop and exit charges survive. Give no
credit for changing an observed branch miss into an unobserved
one. A wider test may reduce transitions without reducing actual
misses. Use a rate range below and above the observed **changes**
as scenarios. Keep the observed sequence separate.

On an ordinary full group, no more can disappear than the original
short work left after the F13 shared-loop credit. Never add another
credit for the narrowings or the high-byte loads on the same visits.
The scalar group proof can free at most one instruction for each
narrowing after the first. Charge the cold path for doing it on
early exits too. A literal path includes at least the test on every
attempt, extraction, output, pointer updates, follow-up group test,
page tail, and the cost of changed control flow. Do not reduce the
CRC work or sparse insertion costs to make this idea fit.

Only two or three distinct highest-potential implementations, after
the ranking is committed. Keep the route, bounds and seed coverage,
all four builds for correctness and all six streams. Require a
positive **increment** over FIUW8 after compiled-path correction
on both splits and layouts before crediting an improvement.
An isolated benefit of one ingredient can justify keeping it
separately. No physical claim and no change to #4101 from this.

## F15c before final prices, 06:47 UTC

Complete the ordered census with the outcome transitions of
other candidate tests. In eight-code groups expect 25–65%
changes on the below-sixteen and exact-short tests, within one
percentage point of each other. Expect a first-literal gate
to remove at least 15% of the eight-code attempts. On a hit,
the eight-byte literal store should straddle a 64-byte line
7–15% of the time for a hypothetical line-aligned block base.
Also retain all 64 residues to avoid assuming alignment of
actual fresh output. Expect no credible second credit from
avoided split accesses and use a charge for the new stores.
Check the extra counts against all earlier fields, D and J.
Use actual ordered changes to estimate a range, and reject
any whole-group claim that relies on free failed tests or
on a lookup before the final edits. Training only.

## F15c result, F16 prices, F17 freeze, 06:53 UTC

All F15c predictions met. [BATCH](BATCH.md) and its receipts give
the results, costs and assumptions. The 37 incremental comparisons
cover four, eight and sixteen positions, related proof variants,
tags and packing, full and restricted tests, CRC, alias and tail
handling. The [arithmetic audit](batch_audit.py) recomputes all
37 rankings and all three leading costs in both layouts. In
particular it gives the unchanged F13 base for eight-code groups.
The ordered two-stage gate on **one** initial literal has more
than twice the changes of the unconditional vector test. Gating
on four literals has 878,247 changes versus 510,108, about 1.72
times. The counts describe different sites and do not add to a
claim about branch misprediction.

**F17.** Build and check only Repeat-8n (R), Offset-8n (N),
Vector-8n (V). They are the three strongest central prices in
the weaker layout. F13 FIUW8 is the incremental control. Hold
all unrelated code fixed. The only algorithmic changes are in
the short group of the existing page speller. Specialize only
the vector extraction for the matched static target. Keep a
portable semantic witness. No change to the reviewed i9 entry
and no additional physical attempt.

**Correctness forecast.** All prior traces, block endpoints,
routes, CRC, committed bytes, malformed and refusal records
identical. Test the new path at every byte value, high byte and
position, the width-one aliases, zero-width edits and high
view offsets. Compare a new external c03 at both layouts to
libbzip2 and the unmodified Rust block records. Predict 0–8%
admission on that external stream. The input SHA must agree
with the already-pinned manifest. A mismatch stops the design
until explained and corrected. Preserving an ordinary fallback
does not waive a fast-path mismatch.

**Work forecast.** Across 113 active training Programs R tests
1,156,108 groups and succeeds 599,242 times. V tests 1,974,851
and succeeds 685,636 times. N tests no literal groups. The
exact code coverage and jump and seed counts must match F13
in every configuration. Predict 25–45% successes for V on held
and 40–65% for R. Expect the per-site change rate on held to
be within 10 percentage points of training. Require these
actual counts for pricing on held after committing the choice.

**Machine-code forecast.** Against FIUW8 at 68/71 instructions,
N's full eight shorts take 61–63 D and 61–66 J. No stack traffic
in that loop. Expect 10–15 instructions and one contiguous
eight-byte store on either packed cycle. A failed vector test
costs 4–6 instructions on a full group beyond N. Expect at
most 8 additional instructions on any zero-position exit vs FI
and no memcpy in grouped continuations. The legacy seed, CRC
and insertion paths should stay within two instructions/band
or one instruction/vector of F13.

**Correction rule.** Recompute the F16 prices for both splits.
Check unobserved release machine paths for every trial and FI.
Use the actual counts of first and repeated groups, including
the eight possible exit positions. At an ordinary group allow
one narrowing instead of eight. At an exit position i allow
one instead of i. At a successful classifier replace the entire
group by the 7-instruction pack and updates. Allow four slots per
actual classifier and two per initial group in R. Compare the
lowered operation difference to the budget, charge overruns,
give no bonus for beating the budget. Keep any extra CRC,
seed or producer cost vs F13. Include called copies if present
and reject an unaccounted route. Do not relax the miss scenarios.
Require exactness, both read and product cuts ≥20%, corrected
positive total and incremental gains in each split and layout.
Count a *classifier* as useful only if it additionally beats N
in both splits and layouts. Report weaker-layout held gain over
F13, predicted +0.10 to +0.43 ms for the best. This measures
static eligibility alone.

## F17 first compiler and held checks, 07:09 UTC

The F13 control now also passes fresh and direct output on the
[427 new blocks](results/f17/fixture-c03.txt) in both builds and
layouts. The unmodified builds on the new base match [all
earlier events](results/f17/current-c03.jsonl), with the same
364 accepted Programs and all edited tapes identical. 11/364
(3.02%) entered the additional optimization. The F17 held
[ordered census](results/f17/held.json) finds 657,108 literal
groups in 1,899,689 tests (34.59%). On repeated groups alone,
566,087/1,107,366 (51.12%). The transition rates are 26.26% and
36.87%, up about 0.43 and 0.26 percentage points from training.
All are within range. An independent [replay](batch_counts.py)
cross-checks both the group counts and which exit and continuation
followed each entry or loop backedge. Retain final groups at
the same continuing-cycle price as F13. No extra savings claimed
for reaching the end of a page.

The first extraction of the release control failed a check for
two CRC loops. It has two *regular* loops (27 and 28) in addition
to the jump, as recorded at F13. Require all three and compare
against the archived path counts. N compiles to 61/63 instead
of 68/71 on a full group, no stack, and unchanged 48/49 on the
small zero-position exit. The 23 and 9 seed cycles, the three CRC
cycles and all five insertion shapes preserve their F13 counts.
Continue full checks before deciding.

**F17b.** Derive c03's whole-stream arithmetic denominator directly
from the unchanged control, including all rejected Programs, and
test on all replayed inputs. Expect 0–3% CRC reads removed on c03
and −2% to +2% products saved, counting every seed even on refusal.
Require exact agreement with the F13 calculation on each existing
split first. Preserve these results as a generalization warning if
a trial loses ground there. The Wikidata selection rule stays fixed.

**F17b correction, 07:10 UTC.** The extra per-block check
`output_read + omitted == n` failed on Wikidata block index 1.
That was my accounting error. The F13 price already uses actual
reads. The omitted logical intervals include the material loaded
but masked at each jump. With g bytes up to the next mark or
tile end, the load includes 64−(g mod 64) masked bytes, even at
zero remainder. Reconstruct every window and tile directly from
the original trace. Require that sum to explain every discrepancy
and independently reconstruct regular, jump, initial and empty
tile arithmetic. Expect the excess loads to be 30–55 bytes per
jump on each Wikidata split. No change to F17 or F17b selection.

## F13 debug and F17b results, 07:14 UTC

[Debug results](results/f13/debug.txt). The initial FI and FW
library tests both failed only `parallel::plan_tests::the_policy_here`.
It sees five allowed cores and a quota of four CPUs. The identical
single-test failure occurs in stock 1e842bc17 and in FI. It passes
on both with the allowed list narrowed to 0–3. The normal FI and FW
tests in that mask give 352 library and 14 decode passes each, 7
library tests ignored. The OI suite is still in progress. Also ran
the normally ignored x4 acceptance test separately with
`MIBZ2_X4_CORPUS` set to the pinned concatenation and
`MIBZ2_X4_EXPECT_PROGRAMS=932`. All three passed. No test changed.

**F17b.** A second accounting assertion was short by one product
per marked tile, e.g. 27 on block index 1. The preconditioning of
the incoming CRC state uses one multiply before the first group.
Count this too. [Tile reconstruction](batch_read.py) now verifies
every original and new block in both layouts and both feature
builds, including the products for rejected speculative seeds.
[Work](results/f17/read.json) agrees exactly with F13. The training
and held masked loads are 8,501,946 and 8,189,293 bytes or 42.80 and
43.86 per jump. c03 saves 1.34% of reads and 0.42% of products,
in range. 353,894 speculative products on its refusals count against
the latter. There is no free following gap on a whole omitted word.

**F17, partial.** The [D tests](results/f17/first-exact.json) on
N pass both feature sets with identical transcripts on all seven
streams and the malformed and budget corpus. Both extra edge sets
pass. [First unobserved code](results/f17/first-routes.json) shows
V in D has 13 instructions on a hit but 68 on a miss. That is
seven above N, missing the 4–6 forecast. Its exit on the first
code to a short head costs 55, seven above FI. [Early
calculation](results/f17/first-prices.json) projects +0.350 ms
incremental held on N in both layouts and +0.079 on V in D.
All still negative under broad cost stress. No decision before
all proofs including the peeled loop. PR #4101 is still at
2622ecdb078c awaiting independent review. No grant requested.
Next, finish V and R and the remaining exact checks. Use the
measured counts to bound what the next CRC pass still re-reads.

## F14 CI and F18 before further counts, 07:20 UTC

The submitted [PR](https://github.com/lmmx/mibz2/pull/4101) has
[22 validated checks](results/f14/checks.json) and ten inapplicable
under a60552acc7. Checks verdict validated on 2622ecdb078c,
full and submit scope. No independent review yet. Do not request
a row grant without it. The separate research branch can continue.

**F18.** Look at the CRC jump loop from the point of view of
the completed tile. Each mark has an exact post-edit start, length,
and seed. The next mark or the tile end sets the limit. The emitted
destination belongs to the same fresh block. Is the relative position
already small enough to remove repeated address checks or a load,
and what else does a mark let the regular CRC loop infer? Use only
F13 training Programs here. All three F17 designs keep these
positions identical by construction.

Searched evidence for seam, CRC action, CRC gap, adjacent LONG,
residue, literal pack, u16 and width certificate. Read C01–C09
and A129 from the first round again. In particular, do not credit
a per-word position table for free, count regular and boundary
loads separately and charge any chain of per-mark multiplications.
No new sparse polynomial multiple, scalar reset per word or rescan
of the tape for neighbours.

**Forecast and rule.** Expect 97–100% of marked tiles to fit
a 65,535-byte window, 90–99% of marks to have at least 65,536
bytes from tile start to the end of the Program, 97–100% to fit
a rebased 65,599-byte window, 90–100% of their jump powers to
fit 2,047 and 40–75% of remainders below 16. At least half the
masked bytes should come from gaps with a nonzero remainder.
Expect 30–70% of regular groups in gaps with at least four each.
Check every tile's marked starts, powers and masked ranges against
F17b, including all terminal tiles and overlapping seams. Verify
both layouts. Count capacities, tape changes, run sizes and exact
fallback cases. No compiler or decoder experiment here. Only
carry a 16-bit shortcut forward if the proof covers at least
90% of jumps and the remainder has an exact safe costed path.
Keep the CRC schedule and physical pin fixed.

## F17 compiled paths and F18 outcome, 07:25 UTC

N passes all four byte, malformed and budget runs with identical
row digests including x4. [All release binaries](results/f17/arms.jsonl),
[continuing paths](results/f17/routes.json),
[static calculations](results/f17/static.json). Spot captures match
the full extraction byte for byte. The vector miss costs seven/eight
extra instructions on D/J and the R repeated miss costs eight/seven.
All miss 4–6. V's first exit on J takes 58 vs 49, a second miss.
V's hits cost 13/15 and R's 13/13. R's first eight take 60/65.
No extra insertion, seed, CRC or call cost. V loses the projected
increment on J, R improves on FI but loses to N on both splits
and layouts. N's +0.350 ms held increment is in range. Keep the
other exact checks in progress even for the losers. No decision
on them before complete results.

[F18](results/f18/train.json) reproduces all marked rows and the
masked loads. All 3,042 marked tiles fit 65,535, maximum 49,031.
Without rebasing 188,157/198,622 have room after tile start
(94.73%). A 65,599-byte window rebased once per tile supports
all marks, including start 65,535 of a final 64-byte group.
99.96% of powers fit 2,047, although the maximum is 8,753.
51.57% of seam remainders are below sixteen. 85.57% of masked
bytes are from positive remainders. 436,671/654,830 regular groups
(66.68%) occur in following gaps with at least four. All seven
forecasts hold. This proof can be priced. A tile much longer
than 65,535 is legal and must not truncate.

**F18b before counting**. The easy cycle for one CRC jump loops
back without a full following group. It accounts for only
48,189/198,622 gaps. Before pricing the rest, identify the mixed
cycle at zero through four following groups by its actual carryless
multiplies and loads. Predict an extra 1–12 instructions to enter
and exit the regular cycle, 27–29 per repeated group, no calls,
two copies of the regular loop and no difference between N and FI.
For a whole comparison, also count the first and final paths
separately when the compiled structure permits it. Require agreement
with the F13 regular and jump cycles, one affine repeated cost
above a single group and trace-level number of visits. If the
mixed path differs, charge the difference on each nonzero gap.
Never extrapolate an unaccounted compiled path.

## F18b result and correction policy, 07:28 UTC

[Compiled loops](results/f18/routes.json) via [tile_routes](tile_routes.py).
All twelve binaries have the same costs within each layout. The
F13 shortest walk around a jump uses the *last* mark on the
lookahead branch then loops like a *nonfinal* mark. On an interior
jump, loading the array pointer and the next start takes two more
instructions. Thus 71/74, versus 69/72. A real following run
costs four to start and finish, plus 28 per group. There are
also 27 per group in the initial run, six to enter and leave
that run. All five F18b forecasts hold, with a fixed-size
prefix copy call before the loops and a 232-instruction final
64-byte reduction, including ret. The variable-length argument
to the prefix copy is the first mark start modulo 64.
The new evidence corrects the interior cost on all arms. The
initial precondition and first vector step lower to four static
products. The nine logical operations in our counters include
the precondition and the zero lanes. Continue to use that stricter
count for the work gate. Distinguish it from retired hardware work.

**F18c.** Starting at F13 and F17, subtract the newly identified
two instructions per nonterminal mark, four per gap with at least
one full group and one per full post-jump group. Leave the originally
amortized prefix and collapse costs in the common baseline.
Forecast a further x4 debit of 0.055–0.11 ms on each layout
and unchanged ordering among designs. Never relax a stopped
classification. Publish previous and corrected estimates together.
Start on training only. Do the held calculation after deciding
what to build. This is separate from the physical rule and remains
a static estimate irrespective of the size of the correction.

**F18d.** Count opportunities to merge a 1–16 byte nonempty seam
with its next full group. Predict 20–40% of jumps qualify, with
35–65% outcome changes if tested at each mark. Also count 32
and 48, zero remainders separately and full group counts with
terminal marks excluded. Check the first partial window against
the actual beginning of the Program, where a backward 64-byte
load may be invalid. Expect 95–100% to be valid overall, fewer
than 100% on first marked tiles. No new decoder.

## F18c/d outcome and F19 registration, 07:33 UTC

[Window analysis](WINDOWS.md). The omitted two loads and mixed
cycle corrections jointly debit 1,620,345 static instructions
in training, about 0.077 x4 ms. Ranking unchanged and in range.
A small positive seam followed by at least one group occurs 33.05%
of the time, with 48.90% transitions. A 64-byte prefix load
ending at the first remainder fits in 96.32% of marked tiles,
only one out of 113 initial marked tiles. All in range. See the
recorded checks for the initial failures as well as the final
identities. The reviewed path still has no independent review
as of the last check.

**F19.** Price at least 25 variants on *training* on top of the
F18 correction to N. Compare each saving to the unchanged
F13 hardware candidate separately if helpful. Account for
pointer and mark changes, entering the regular run, fixed frame
or scalar fallbacks, calls, moved loads, initialization, and
extra arithmetic. Compare a shorter last reduction with carrying
the unreduced state. For each interval with a special case use
the outcome changes from the actual ordered marks, with the
F16 central scenario and high-miss sensitivity. A favourable
instruction-count estimate may retire 85% of incremental slots
at most. Charge each new instruction fully. Give no hardware
memory benefit for masked operands on their own. A different
instruction mix does not earn independent savings on both memory
and issue. Keep removals ×0.90, additions ×1.25 for stress.

Expect 0.03–0.18 ms extra at best, positive for a sentinel
paired with the 16-bit load window, under 0.06 ms for the
close by itself. Expect no positive combination under full
stress and no profitable data-dependent lane merge on its own.
Build at most the top three by incremental savings in the
weaker layout, requiring +0.02 ms centrally and a proved
fallback. If two or more of those are near-identical variants
of the closing register, take only the higher price within
each of the following three policies. Preserve the original
per-tile close, replace it by a shorter one, or continue into
the next tile without closing. Prefer the best original-close
control as an ablation over a second minor variant. Keep
separate any design that changes when marks are issued by the
speller. Do not build a fourth. No F19 choices on held evidence.

## F19 choice and F20 freeze, 07:39 UTC

F13 OI finished with 352/352 active library and 14/14 decode
tests passing. The F17 V replay matches every reference row in
all four builds, including predicted literal probes and copies.
Repeat still running. [F19 comparison](TILE-PRICES.md) prices
50 designs and reproduces their order by independent arithmetic.
Strongest central projected gains over F18-corrected N for the
three terminal policies are +0.0922 (48), +0.0883 (47), +0.0738
(41) x4 ms. All forecasts pass. Implement only 41 Range, 47
Compact, 48 Carry in the scratch overlay. Freeze the actual
choice before reading further held work. Keep PR #4101 fixed.

**F20 correctness.** First check F18 on held. Predict 98–100%
of held marked jump loads fit the rebased view, at least 90%
fit at the tile start. Require exact recovery for short supplies,
long tiles, partial pages and every count, clear error and budget
query. Repeat both flag layouts, matched AOT and portable,
all prior streams, x4, a fresh distinct c02, all block endpoints,
output bytes, CRCs and original decisions. Predict 0–8% additional
admission among c02 Programs. Compare at least every remainder
0..63, full and zero following groups, nonzero incoming CRCs,
the largest legal marked width, final tile lengths 65,534–65,536
and rebased starts including 65,535. Independently verify deferred
and compact arithmetic on constructed data. At 510 real marks
the 511th slot is an end sentinel. No changed unsafe code.
If a test exposes an error, record it, correct it and redo the
affected checks. No data-driven tuning on held or on i9 results.

**F20 counts.** In training expect 3,042 marked tile windows and
198,622 jumps retained. Range should reproduce the complete F17
work record apart from new counters. Compact should add seven
PCLMULs per marked tile. Carry should trade all but the last
reduction for the unreduced state between calls, keep logical
products within 0.1% of N and change at most 0.1% of its input
read bytes. Distinguish the four compiled first products from
the nine logical before this change. Reconstruct the cost of
unmarked calls and any large tile fallback. Check every old
counter, explicitly accounting for the ones a policy changes.

**F20 compiled forecast and decision.** Predict the same grouped
copy path within two instructions per group and no extra calls
in that loop, no worse than one extra instruction per seed vector
or two per insertion, and no calls inside the marked CRC loop.
Expect the new continuing jump at 55–66 instructions D and
56–69 J, the full ordinary groups at 27–29, and the final 232
instructions to fall to 40–90 on Compact, under 35 for Carry's
state save excluding the last block close. Preserve the price
of the unchanged prefix memcpy. Account for every backward path
and full group in the loop and for setup/teardown. Compare the
whole relevant compiled instruction difference to the F19
undiscounted issue budget. Charge excess slots, grant no bonus.
Charge new speller, seed or producer overhead separately as in
F17 with zero free changes. Do not discard setup or a fallback
just because it is outside the hot loop. No unsupported code
path qualifies. Hold read and product cuts at ≥20%, require
exactness and positive total and incremental savings over N in
each split and layout. Require a new closing policy to beat Range
on all four for a preference. Forecast best weaker held incremental
gain −0.04 to +0.10 ms. Keep adverse stress visible. This screen
cannot authorize a second physical attempt.

## F20 held geometry and pre-build correction, 07:42 UTC

All [186,695 held jumps](results/f18/held.json) fit the rebased
window. 94.50% fit from tile start. [Corrected control](results/f18/control-held.json)
subtracts 0.0742 ms from the held x4 estimate. FI is now
0.3562/0.1135 ms and Offset 0.7057/0.4631, D/J. This check
was after selection commit 8cf2cb0b3. No change to the pin.

**Forecast miss before code.** The compact close cannot assume
the unshifted fourth lane has degree ≤94. The incoming group
may put any 128 bits there. Multiplying its arbitrary high 64
bits by the 32-bit factor for eight bytes can itself create
bits above 63. Shifting the other three lanes takes six products.
Multiply the fourth high half as well. Now the combined high
part fits 31 bits. One final product can fold it into 64 bits.
That is **eight** total rather than seven. Charge at least the
extra product and merge (two slots per compact close) against
47, in addition to any further terminal excess. Check every
individual bit of all four lanes. No other design promoted and
no lowering observations used in this correction.

## F17 final and F20 first paths, 07:58 UTC

[Complete F17](BATCH.md#f17-outcome). All twelve builds match
the expected records on every block and case. The selection
rule retains only Offset. Its held increment is +0.3496 ms D/J
against FI. Repeat's smaller +0.278 / +0.301 misses the extra
classifier requirement. Vector is negative on J. The earlier
misses of the 4–6 instruction budget stand. The F18 correction
is shared. All these wall figures are static projections.

F20's [c02 control](results/f20/control-c02.jsonl) agrees on
503 blocks in all four configurations. Six of 350 Programs were
admitted (1.71%, in the predicted range). [Independent prediction](results/f20/expected.json)
puts the CRC read cut at only 0.83% there. Products rise 0.10%
on Range. Carry has no marked fallbacks on any observed input.
In the fitted splits there are 9 / 4 unmarked nonempty tiles.
Check all predictions against the actual per-block counters.

First [compiled results](results/f20/first-routes.json).
Analysing the Offset control originally compared addresses to
the FI version of the shared F18 record. Require the same arc
costs but compare addresses and binary hash to the Offset row.
Range has a continuing jump of **62 / 63**, prefix and post
groups 27 / 28, no inner calls. Its 234-instruction close
includes return. In J the post group entry rises to five.
The full grouped short path remains 61 / 63. First matched D
passes 1,537 lane states, 579 constructed tile calls and 452
old assignments. Complete the matrix, including all refusals.

**F20 outer accounting before aggregation.** There are 96
anchored segments in every nonfallback Program. Enumerate
successful emit paths between page calls with segment edges
separate from regular page edges. Charge the final indexing
helper and any inlined close. If the two boundary counts do
not add independently, resolve the segment tails exactly or
use the costlier feasible bound for trial, cheaper for control.
Predict 0–6 additional instructions per page and 8–36 per
framed tile net of the page. Include eight extra zeroed bytes
per active block. For Carry give retired stock calls at most
the repeated full step price. Charge unmarked prefix and calls
as well. Use a zero-retirement sensitivity. Do not use credit
for removing an empty stock call's body. All F20 rules still
apply. PR #4101 remains open at the same pin with no review.

## F20 segment supplement, 08:02 UTC

[First matched Range replay](results/f20/first-exact.json)
agrees on eight streams including every old and new counter.
[Outer routes](results/f20/first-emit.json) give 38 / 41
instructions on an ordinary page transition for Offset, 40 / 43
for Range. The relative cost of reaching the next segment changes
from seven to eight if there is no flush. Classify the actual
branch edge, since both paths can reach its destination. Reject
the impossible combination of a 32 KiB flush with no update but
a subsequent nonempty final tile. Compact D's first extraction
gives 80 instructions including the final return, in 40–90.

**Before recording segment ends.** Resolve the one-instruction
difference without assuming which full pages end a segment.
There are 96 segment ends per accepted Program including the last.
Predict 0–2% of those will be full in each split, and at most
10 such full ends at a flush per split. Require identical per-page
tapes, unchanged base and extended rows in both layouts, and one
end at every partial page. Use only these boundaries to count
the outer routes. No decoder reads the additional records.

## F20 initial debits and F21 bounds, 08:10 UTC

[Both D feature checks](results/f20/first-exact.json) on
Range agree throughout. The c02 [new master capture](results/f20/current-c02.jsonl)
has identical decisions and edited traces in D and J. The D
[segment replay](results/f20/mix-D.json) records 35/10,848 and
43/10,176 full segment ends, within forecast, including one
and three coincident flushes. A Python observer originally
added two NumPy booleans as logical OR. Converting each final
flush to an integer first recovers all four of them. No decoder
counts changed. Require identical results in J. The Carry D
outer loop moves a register between the length comparison and
its branch. Accept only flag-preserving moves and alignment there.
Its out-of-line scalar fallback is excluded. Any call to that
path would disqualify this calculation. Independent prediction
and observed counters must both exclude it.

[Provisional calculation](results/f20/initial-D.json) including
the real page paths. For D, preliminary held gains of +0.0461,
+0.0594 and +0.0415 ms for Range, Compact and Carry. The
individual 64-instruction jump and extra dispatch on Carry make
its faster 13-instruction state save a net loss against Compact.
The initial ranking misses. Range and Compact add 2–3 slots
per ordinary page and 19 on a full marked flush. Compact pays
80 to close instead of 234. Negative stress throughout. No F20
decision until complete evidence. Continue J and all exact tests.

**F21 before counts.** A regular training Program already
has its maximum rounded write H ≤ 16,384. Every raw page
holds at most 256 u16 codes. After a LONG the previous proof
for 4,096+H bytes is consumed even if there are many more
kilobytes safe in the very same borrowed window. Can this
bound simultaneously cover many exits, their continuation
writes and the relative CRC starts? No new per-rank or tape
state. Review [prior work](BOUNDS.md) before selection.
Hold F17 Offset's group size, 128-byte head, seed eligibility
and exact suffix semantics fixed. F20 affects the CRC consumer
independently. Keep the F14 physical branch fixed.

Use only training counts from the F17 control. Reconstruct
every view, clamp, grouped byte, action start, exact suffix
and tile at the observed positions. Count how many fresh
views the same done work needs if the initial view survives
an extension. Expect 91–96% fewer views, zero changes to
grouped visits with the same guard, and fewer than 1% of
active pages needing even one in-page rebase. Test 16, 32, 64,
128, 256 and 512 KiB windows separately, charging extra fills
and any change in grouped membership. Another sufficient proof
uses the maximum per code on the whole remainder. Predict it
covers under 60% of 64 KiB view starts and 60–98% at 512 KiB.
Price any loss near the final bytes. A fact about observed
lengths is never a bounds proof on a new input. On the largest
view, if a 512 KiB slice cannot be borrowed, use the exact
path or price a fallback. No new code before another 20+
distinct prices. Choose at most three. The emitter-only
question is priced relative to Offset before choosing a CRC
closing policy. A final combination must pass the complete
tests without adding results from unrelated binaries.

## F20 cross-check and F21 outcome, 08:14 UTC

[Range](results/f20/range-aot.txt) and [portable](results/f20/range-portable.txt)
all agree across eight inputs, direct and public, per-event
and mutation transcripts. [Both segment observers](results/f20/ends.jsonl)
and [page mix](results/f20/mix.json) match. [All three paths](results/f20/routes.json)
and [emit loop](results/f20/emit.json) extracted. The [static
comparison](results/f20/static.json) puts Compact ahead on
both layouts before exact checks. In J the Carry jump costs 65
against Compact's 63. No advantage in other loops. No F20
decision until finishing the other eight exact checks.

**Additional correctness forecast.** Use the same quota-matched
affinity and public x4 acceptance experiment as F13. On Offset,
Range, Compact and Carry expect 352 library passes, seven ignored,
14 decode passes, 932 x4 acceptances and exact equality with
the bypass. For these checks use the paired static target and test
profile with assertions and overflow checks. Omit debug symbols
and incremental compilation. Keep each target isolated.

F21 [training replay](results/f21/train.json) matches both
layouts and all original counts. 765,666 / 818,743 = 93.52%
of view setups go away in a 65,664-byte window. Zero additional
mid-page borrows. Even a 16 KiB index plus 128-byte overlap has
only 32 restarts on 27 pages. All in range. On 9,226 actions
the new base precedes the tile start. Compute the absolute
position before subtracting, or prove the final sum and bias
in wrapping u32 arithmetic. Applying the maximum rounded
write to every code left in a newly borrowed remainder covers
310,054/818,743 (37.87%) at 64 KiB and 726,693/818,743
(88.76%) at 512 KiB. Neither is a universal guard. At whole
page entry only 4,080/53,077 fit the former worst-case bound.

**F21b before counting terminal effects.** Keep the training
restriction. Reconstruct the entire external page operation
from entry through return. Include the branch to and return
from an exact suffix even for empty and partial pages. Hold
its callee body fixed. Charge any change there. Require exact
recovery of the previously observed 47,944 suffix calls across
all active pages. Expect almost all exits to use the
continuing rule (98–99.5%). Compare the new whole-body counts
to F17's simplifying convention including the continuing price
on the last group. Predict net 3–7 million slots of entry and
ending work after using that convention. Do not add the absolute
total as an F17 correction. That ledger already prices suffix
and page overhead. Use only the actual candidate difference
for future corrections.

**F22 price rule.** For at least 20 mechanisms price the entry,
full groups, continuations, actions, suffixes and slow path as
applicable. Estimate a central 85% realization of removed issue
slots. Limit the simple rebase saving to the six slots already
charged per new view, regardless of the longer compiled sequence.
Charge index narrowing or extra arithmetic, guards, bucket and
view changes, extra fills and predictor exposure separately.
No credit for changing exact coverage without demonstrating its
new members. No extra copies credited. Predict +0.08 to +0.30
x4 ms for the best after modelled charges. Require positive
increment and total in both layouts. Choose at most three
competitive mechanisms with separate effects, prioritizing an
ablation over a second view size alone. Keep F20 independent.
No decoder edits for these ideas before committing the prices.

## F21b paths and F21c strict guard, 08:19 UTC

[131 feasible shapes per layout](results/f21/routes-train.json)
recover the grouped F17 total, including each exact call site
and successful return. [Training frequencies](results/f21/mix-train.json)
include all 47,944 calls and 765,666 continuing exits out of
776,661 (98.58%). Relative to charging a continuing cycle alone
the outer page slots rise 5,309,000 / 5,410,673. Both forecasts
hold. The first matched and portable D Compact rows pass all
eight streams and cases. On x1 the additional 47,184 products
are eight per marked close as corrected.

**F21c.** A window containing every physical write may still
admit extra grouped visits near the block's final bytes compared
to the old policy. Study the stricter whole proof
`off + H * remaining + 4096 <= window` on training. This retains
the old suffix eligibility even after any positive number of
long visits. A final run with fewer than eight codes always
uses the exact tail. Expect 70–85% of 512 KiB page entries and
4–9% at 64 KiB to qualify. Keep actual hit and transition
counts. Separately test that `used + 256 <= 510` at each page
entry follows from all emitted marks covering ≥129 bytes and
a tile still shorter than 32 KiB before the page. Measure only
the event histogram needed to price a fixed 256-slot tranche
or retained counter. Check residues, guard behavior and action
indices with an independent scalar replay before implementation.

The stricter [test](results/f21/strict-train.json) qualifies
3,764 / 53,077 at 64 KiB (7.09%) and 42,559 / 53,077 at 512
KiB (80.19%). Both within range. 41,305 pages issue at least
one mark. The first 16 KiB check incorrectly assumed all
same-page transitions reuse their view. The 32 restarts are
the exact difference. Require reuse plus restarts to equal
all same-page transitions. Both layouts then agree with every
old outcome, start and width in the scalar trace.

**F22 sampling before prices.** Take one strong simple reusable
view, one additional local mark-cursor design and one genuinely
different proof or dispatch. Within a class take the maximum
weaker-layout central increment with positive total and delta.
Preserve the comparison to an otherwise unchanged 64 KiB
speller. A pure width change without a new proof does not get
a second build. Expect the 64 KiB base to lead smaller and
larger simple views. Expect an explicit cursor to beat offering
an entire checked mark array. Require a faster price than the
unchanged control for any choice. No measurement on the held
partition until committing selection.

## F22 choice and F23 freeze, 08:26 UTC

The [fifty estimates](PAGE-PRICES.md) use the [same F18
control](results/f18/control-train.json). The first pricing
script looked for a retained column in the F17 event file.
Use its actual short plus long visits. The [audit](results/f22/audit.txt)
reconstructs all fifty D and J prices and the subset. The
+0.1372 ms best increment is in range. 64 KiB leads simple
views and the local cursor narrowly beats a mark span.
[Choose](results/f22/choice.json) W64, LB64 and TB64 only,
against F17 Offset to isolate the changes. Keep F20 and the
fixed i9 request separate.

**F23 correctness before held or code.** Keep the F17 tape,
admission and all actions exactly. Only the number of physical
64 KiB view setups may change. Count logical short runs and
clamps the old way in the observer and add independent counters
for actual borrows, clamp counts, reuse, negative origins and
actions with a negative origin. Predict the same 91–96% cut
on held, at most 1% of held pages starting a second window.
Check every row of both configurations in D/J, every endpoint,
CRC, fallback, malformed error and budget check. Include x4,
c02–07 and a fresh distinct c01. Expect 0–8% additional
admission among c01 Programs. Test constructed windows with a
late clamp, multiple crossings, no spare byte at block end,
u16 wrap boundaries, maximum-length LONG, positive and negative
tile bias, all 256 possible inserts, 254 prior inserts and
a mixture of edited and zero-width cells. No changed unsafe.

**F23 compiled forecast and rule.** Preserve the full short
group within two slots of 61/63 and no new calls on any grouped
continuing path. Predict 35–45 D and 36–48 J slots on a
continuing initial small LONG, and at least three fewer slots
for a typical continuing marked copy vs Offset. Expect LB64's
central estimate to lead. Expect the best weaker held
increment between −0.04 and +0.16 x4 ms. Compare observed
issue slots to each proposed raw difference before the 85%
discount. Use the actual page entry, transition, terminal and
suffix edges (F21b). Charge every missing slot, no extra benefit
for beating the raw budget. Include any other changes in the
outer emit, exact suffix, insertion, seed and CRC code. Require
an unchanged suffix body or a separately verified debit. If a
branch falls outside the proven model do not qualify it.
Keep the prior input and product gates of 20%, require positive
total and incremental gains in both splits and both layouts.
Prefer an extra cursor treatment only if it beats W64 on all
four. Report stress. Do not infer machine time or submit
another i9 attempt.

## F23 first lowering and F24 plan, 08:47 UTC

Both [held windows](results/f21/held.json) and layouts agree.
50,807 initial windows and no restart remove 741,516 / 792,323
setups (93.59%). 9,127 actions have a base before the tile.
[Both control traces](results/f23/trace-c01.jsonl) match for
463 new c01 blocks including 386 Programs. All four Offset
[references](results/f23/control-c01.jsonl) match as well.
The AOT D launch and the initial observation command read the
fixture before its manifest existed. Resume unchanged once
[the manifest](results/f23/fixture-c01.txt) exists. Both W64
D builds pass 1,357 extra page cases and the original 452.

[W64](results/f23/w64-routes.json) has 61/63 slots for eight
shorts, 39/43 on the smallest LONG, 79/83 at the first 64 B
continuation against 96/100 before. The eight extra entry
instructions and final exact transitions are included. On D
the trace walker initially omitted the last jump to the return
epilogue, then found all 131 shapes when included. The two
checks of the same remaining tape length must agree. Previous
and new exact code after relocation matches. On both layouts
the [paper increment](results/f23/w64-static.json) is retained,
+0.121 train and +0.119 held, pending verification. Static only.
The raw instruction differences exceed paper by 3.95M / 2.30M
in training. Do not award a bonus. Count the 3,413 / 18,559
speculative products of the 4 / 10 refused Programs separately.
F21 observes active pages so its totals alone omit these costs.
F13 and F20 already account for them in both splits.

**F24 before counting.** Test how much of the actual continuation
path can consume the extent discovered while building each fixed
head. Source offset, exact width and rounded limit are distinct
from the branch that emits a jump. Paired head metadata could
remove a second dependent read and redundant bounds. A uniform
transfer quantum might amortize the odd-line test. Neither gets
credit for a missed branch or a saved slot just for existing.

Use the same first 117 and their actual final words, including
unreferenced words. Match both layouts, the active suffix count,
source tape size or a proved upper bound, all 193,751 grouped
actions and 551,225 continuation lines before pricing. Check
for intervening edited shorts and gaps in the head indices.
Expect 97–100% of active Programs to permit an 18-bit tape
start and at least 90% a 16-bit start, 20–45% of continuations
to need one line, 40–65% odd, and >60% of the source addresses
of continuations to be in words used more than four times.
Measure byte and line spans by residue, do not infer actual
misses or latencies. Count overlapping reads from the original
tape, extra initialization and the extra bytes per frame. If
these data cannot establish the address bound, require a
checked escape, charge it and do not claim coverage.
Price at least 20 on this evidence before any more builds.
Use the F17 Offset control so tests can proceed independently
of the page variants. Keep the fixed transfer comparison alone.

## F23 through W64 D, F24 counts and F25 freeze, 08:56 UTC

[Both W64 D checks](results/f23/w64-d.json) completed for all
nine inputs, x4 and cases. [Paired](results/f23/w64-d-aot.txt)
and [portable](results/f23/w64-d-portable.txt) builds match.
The [replay](results/f23/expected.json) needed NumPy integers
cast before JSON output. Admission on c01 is 29 of 386 (7.51%,
forecast 0–8%). Failed Programs speculate on 2.94 MB there.
For [LB64 D](results/f23/lb64-d-routes.json) the second raw
compare is separated from its branch by a reload of the
address to update. Count it and verify the flags survive.
61, 36, 78 for the three paths against 61, 39, 79 in W64 D.
[Training +0.137, held +0.134](results/f23/lb64-d-static.json).
No selection on these partial results.

[F24](TAILS.md) matches both active populations in the training
layouts, with holes after every edit region and 1,491 actual
grouped actions beyond a hole. Start u16 covers 108 of 113
active Programs for continued words, u18 all. 97.67% of
grouped continuations are of words used more than four times.
29.49% are one line and 59.27% odd. The forecasts hold.
Unconditional 128-byte continuation pairs at the old starting
offset would overrun the current padding 11 times and add
7,349,184 bytes. Unchanged starts without more padding or
a fallback are inadmissible. [Raw counts](results/f24/train.json).

**F25 before pricing.** Work against corrected F17 Offset at the
producer and on every fast and exact path. Keep F20 and F23 out of
the prices and keep F14 fixed. Price three families, moving the
start or extent, changing the continuation loop and combinations.
At least 20 proposals with separate ceilings and charges. Use
the original composition law, 85% of old issue work, all new
issue, preparation, bytes and alignment costs. Give *zero*
primary benefit to fewer cache misses or split loads. A word's
slot may still be needed for CRC, and no source establishes a
per-split gain. Show a separate small alignment sensitivity.
Do not count a removed branch as a saved misprediction. Price
at least 0.60 misses per introduced rare outcome, including
exceptions for ordinary inputs. Charge the full byte increment
for overlap even on in-range loads. A different group quantum
that needs more guard must price all affected paths or remain
out of the build set. No changes to the tape, guard, marks,
committed output or edited widths in a proposed build.

Forecast local u32 start or packed pre-rounded length leading
among head variants, and one 64-byte step in a counted loop
without a parity tail leading among continuations. Expect each
best train gain in [−0.06,+0.13] x4 ms, weaker layout. Fit
at most the two best positive families plus their combination
only if it beats both separately under both D and J. Within
each family rank by minimum central gain, break ties by less
extra memory then lower producer complexity. Do not carry a
nonpositive case just to fill the set. Freeze paths and exact
tests after seeing the prices, before any implementation.

## F20 full decision, F23 partial and F25 selection, 09:11 UTC

**F20.** [All twelve checks](results/f20/exact.json) match
[the per-block predictions](results/f20/expected.json).
[Final ranking](results/f20/decision.json) matches the prior
unobserved screen exactly. [Compact](CRC-HANDOFF.md) improves on
Range on all four cells. Held increment over Offset +0.0594 /
+0.0703 ms against −0.04 to +0.10 weaker and nominal +0.0837.
Carry saves state in 13 slots but its last close and each
jump erase that advantage. Outer misses include seven per
no-close segment page for Carry vs forecast up to six and
a J final tail of 39 extra for Compact. The one-product miss
was corrected in F20 before implementation. External transfer
remains poor. Additional debug checks ongoing.

**F23.** [All four W64 receipts](results/f23/w64-exact.json)
agree on nine inputs. The [six unobserved builds](results/f23/arms.jsonl)
give [131 transitions each](results/f23/routes.json). The
[provisional ledger](results/f23/static.json) keeps LB64 ahead,
+0.134 ms held versus +0.119 for W64 and +0.125 for TB64. It
also removes 1.01M stack accesses on held while the fixed
mark span adds 1.61M. Each preserves 61/63 for eight short
visits. LB64 has 36/40 on a small LONG and 78/83 on the
first marked continuation. Still need the verification matrix.

**F25.** The [61 prices](TAIL-PRICES.md) select D32Q,
S64 and their combination. Both stand-alone values hit.
The prices initially looked for 140-byte alignment outside
the F24 record. Replaying with this additional stride matches
all prior counts in both layouts. The separate arithmetic
audit matches both layouts, including 4,147,000 vs 4,204,137
eligible control slots in the original tail. Price the lower.
No new decoder code yet.

**F26 before held, code and tests.** Freeze exact true width
and rounded continuation, all previous short groups, consumer
records and CRC. On held expect 91–100% of the active Programs
to fit 16-bit starts and >95% to fit 18 bits, 40–65% odd
tails and more than 60% of actions on words used at least five
times. All proposals keep the original absolute u32 start even
when a narrow alternative would happen to fit. D32Q stores it
beside the exact u16 width and rounded u16 span. S64 uses one
counted loop over 64-byte lines. Combine without more changes.

Require direct and fresh public bytes, all endpoints, fallbacks,
CRCs, budgets, all 425 mutation results and every previous
observer cell to agree on both configurations in each layout.
Verify ordered counts against the F24 reconstruction and test
the metadata and 64-byte tail through 16,384, unvisited holes,
all relevant line residues, clipped and clamped cases, maximum
marks and count edits. Include all prior corpora, Wikidata x4
and the remaining independent chunk c00. Expect 0–12% active
on c00. If a check fails, report it and the cause before any
correction. No unsafe changes.

Predict the same eight-short body within one slot of 61/63.
For D32Q predict a decrease of 2–6 slots per fast continuation
and within one slot on a small LONG. Predict at most five extra
slots per prepared head and no new helper call in the body.
For S64 predict a three- or four-control-slot repeated line plus
four data instructions with no parity peel, no calls. In case
of unrolling, count actual paths. Compare complete page and
setup costs to their respective paper budgets and charge each
shortfall separately. No credit for unused budget. Include
insertions, seeds, exact suffix, caller and CRC. No eligibility
with extra calls in the fast loop, unsupported paths, or a
loss of the 20% read/product gates on Wikidata. Require
positive incremental and total gain in both splits and layouts.
Only prefer the combination if it beats each single change
in all four. Expect the best weaker held increment −0.06 to
+0.06 ms, D32Q more likely to survive than S64. Report both
adverse sensitivity and over-budget misses. Do not reopen
the registered pin or run a second machine trial.

## F26 held facts and setup paths, 09:19 UTC

On [held](results/f24/held.json), 98/106 active Programs fit
16-bit continued starts (92.45%), 106/106 fit 18 bits. Odd
114,684/182,401 (62.87%), repeated 177,384/182,401 (97.25%),
all in range. The [expected changes](results/f26/primary.json)
are 34,515 / 34,342 heads including holes, 193,751 / 182,401
grouped actions and 551,225 / 481,790 continued lines. No head
writes due to fallback in either split.

Before comparing candidate setup, the Offset preparation loop
spills and reloads the 128 B copy across a grow test. Enumerate
the four normal entries (front and tape reservation, each reused
or grown). A successful reserve leaves room for all heads and
the 111 B pad, so no grow_one or extra resize allocation on a
real push. Require the actual padding fill. Charge the largest
matched entry increase on every admitted Program. For a hole,
ordinary head, retained seed and new seed enumerate successful
loop and final paths separately, using the sparse last width.
Do not credit an unexpected decrease outside setup. Expect no
new call on any path, no more than five extra instructions on a
head as registered, and entry within six instructions. Keep
this debit separate from page differences.

## F26 first result and F27 question, 09:31 UTC

On D, [D32Q](results/f26/d32q-d-static.json) misses. Its first line
saves just one slot and the next three cost three to four more.
No change on small heads or the eight-short path. Preparation adds
five per populated head (top of forecast), zero on holes or entry.
Page savings are −41,711 / +20,033 instructions on training / held
against +968,755 / +912,005. Charge both the page shortfall and
70,335 / 70,705 excess setup slots. The increment is −0.01995 /
−0.01662 ms. No interpretation as elapsed time. Prioritize the
registered S64 and combination. All other gates remain.

**F27 before counting.** c00 has 25/343 active (7.29%, in range).
Four external chunks still increase products over stock. Can
pre-existing bounds on the final dictionary avoid paying the seed
and sparse dictionary work on rejection? Do not study the front,
rank steering or chase implementation. Compare only the fact
available *before* seal (allocated nodes, retained rows and
the reserved code stop) with actual acceptance and refusal.
After seal distinguish failure known on a short insertion,
failure on an edit and later checks. Predict at least 80% of
unused products on raw rejection across all eight external
chunks and 25–75% on Wikidata. Among training Programs expect
a simple conservative guard to retain ≥90% of active Programs
and avoid at most 50% of unused products. Measure the distinct
work of duplicating short slots even if no guard avoids it.
Keep the dirty escape that the real decoder must handle.
Price threshold families independently of held results.
Use c07/c06 as secondary development cases for fallback only,
c05 through c00 as external validation. No rescoring after
seeing held values. No decoder construction before new prices.

## F23 through LB64, F26 D32Q, F27 training, 09:37 UTC

All four [LB64 runs](results/f23/lb64-exact.json) match every
block and the 425 mutations. On Wikidata, 103,884 window opens,
1,507,182 reuses, 18,353 marked uses with negative bias. TB64
is still being checked. The [D32Q screen](EXTENTS.md) fails
on both layouts, including ten additional instructions per
populated head on J, twice the forecast. D32Q direct, fresh
and malformed checks pass on both D builds including c00 and
x4. Continue both J builds, S64 and the combination.

The [early census](decline_census.py) reproduces Offset in
four builds, ten files per stream set. Training raw rejection
accounts for 1,785/3,413 unused products, the rest on two late
edits. Testing allocated nodes plus 256 plus 8,704 against the
native stop rejects 3/113 useful Programs and avoids 890/3,413
wasted products (range met). In c07 and c06 the 357 and 360
refusals are all raw width overflows. The native guard avoids
385,738/392,227 and 384,123/399,219 wasted products but also
rejects one of eight useful cases in c06. The duplicate
16-byte short writes alone are 2,007,808 / 12,437,792 /
12,725,664 bytes. No cost assigned yet. F27 held and external
still sealed against the next ranking.

**F27b before width spill census.** Can all these Programs use
the fast consumer anyway? A fixed 128-byte head can also hold
a short suffix with its actual length. The edit loop has already
installed that suffix. Using it *unchanged* can delete the whole
post-edit redirection and its spelling eligibility decision.
Check the number of visits that would take a 128-byte copy
instead of a 16-byte copy. Cross-check exact assignment in dense
creation order, final widths, stop and visit counts. No new
opportunity on a failed edit or unrepresentable stop. Predict
at least 116/117 active in training and over 95% in c07 and c06
with an unrestricted spill, but only 0.02–0.20% of training
visits and under 5% of either development chunk on short heads.
Check zero-length edits as visits. Before pricing distinguish
the spill-only case from the case with no redirect, and the
incremental continuation, guard, path and CRC costs. Charge the
extra heads and every restoration on a real refusal. No change
to ordinary dictionary construction or allocation evidence.

## F27b before the page replay, 09:42 UTC

[Spill census](results/f27/spill-train.json) by original assignment
order agrees across layouts. All 117 training Programs fit,
at least 6,288 slots left below stop. 128 raw overflows cause
2,769 visits. Another 503 appended edits would overflow if we
still redirected. Keeping every edited short in its own head
means 6,984 total short-head visits including 2,128 empty edits,
0.05355% of 13,042,101 visits, in range. Peak logical arena
180,830 bytes. The [c07](results/f27/spill-c07.json) and
[c06](results/f27/spill-c06.json) upper bounds cover every
Program too, 1.567% and 1.559% short heads. Most excess visits
are width two. All such exposure is charged.

**F27c before work accounting.** Reconstruct all page control
paths, entered groups, early exits, tile closures, masked
bridges, speculative and effective products for every original
Program. Require exact agreement on Offset. Undo refusal on
paper only where bounds fit. Compare short spill with and
without redirect against an ideal fully packed counterfactual.
Charge all extra copies, real page paths, exact suffix, changed
outcomes and setup separately. Expect an additional 0.5–3.5
percentage points of CRC read and product reduction on training,
and at least 10 points of each on c07/c06. Expect fewer than
8,000 additional fast exits on training, over one million on
each external development chunk, and under 0.5% change to
ordinary complete groups on training. Report every miss. Keep
all other F27 splits private to the later check.

## F26 S64 D extraction failure and F27c training, 09:44 UTC

The S64 D compiler still peels one line and loops by two. It
misses the three/four-control single-line forecast. The first
extractor saw 42/131 paths. Its shared CFG helper iterated by
adjacent instruction pairs, dropping the outgoing edge of the
*last* instruction. In this binary the success site is after
the return, ending in a direct jump from fecae to fec8c. All
89 missing paths complete by that edge. Correct direct branches
at the end of a symbol, never fall through to another symbol.
Require the full path contract, the same call-free continuations,
unchanged Offset in both layouts and all prior F23 paths. Do
not change decoder binaries or pricing.

The independent training replay agrees in D and J. Admitting
all 117 Programs reduces reads by 45.379% and products by
42.202%, +0.946 / +0.912 points in range. Spill alone raises
grouped exits by 3,206 against ideal packing and loses 1,450
ordinary groups. Without redirect these are 6,789 / 2,855.

## F26 single loop and F27d, 09:52 UTC

[S64 lowering](results/f26/s64-static.json) still has a peeled
singleton and a two-line loop. The corrected extractor recovers
131/131 paths in D. A fresh comparison of all ten old reports
(six F23, two Offset and two D32Q) is identical. S64 saves one
instruction per continued visit in D, two on a singleton and
one on longer visits in J. It misses both page budgets. Charge
the original conservative realization discount. Estimated held
effect −0.01825 / −0.01511 ms. TB64 also passes both D tests.

For training, repricing all Programs under ideal width packing
recovers 0.06824 / 0.05635 ms before any spill charges. For
c07 read 13.303% and product 11.894% gains versus stock, but
1,139,117 extra exits if staying in place. Weighted exposure
there matters. See [accounting](spill_base.py).

**F27d before reference and allocation count.** Reprofile
the unchanged a60552acc7 source with a safe observer. For every
raw nonliteral short test exactly one band per code. In the
ordinary accepted case expect pre-edit band multiplicity to
equal final occurrences plus final replacements on every code.
Compare all ordinary traces, both layouts, existing F2 original
IDs wherever recorded. Predict at least 2/3 of training and
1/2 of c07/c06 two-byte overflow visits on codes of multiplicity
at least 8, and spare potential from at least 40 singleton
two-byte codes per overflow block on average. Use only creation
order and the current band width for an online decision. No
future frequency, order statistic or held count may instruct it.
Keep every scalar and malformed path correct even if a count
has no relation to actual visits. No information crosses into
the chase. This is unrelated to lockstep sibling exits, pair
merges or a hash lookup. No timing. Compare aliasing empty and
one-byte edits as well. Price every additional insertion test.

## F26 through D32Q, and training prices in preparation, 10:00 UTC

The [D32Q ledger](results/f26/d32q-exact.json) now covers both
portable and AOT D/J, ten streams including c00 and x4, all
width and page witnesses and the full malformed matrix. No
disagreement. The combination D still misses the paper target,
591,921 vs 2,105,823 fewer page slots. The held increment in D
is −0.01831 ms. Finish the whole registered comparison.

For c06, the [projection](results/f27/replay-c06.json) puts
product savings at 12.608%, reads 14.010%, and 1,139,836 more
fast exits on Stay. Thus the c06/c07 forecasts held. The
[original ID ledger](results/f27/band-original.json) independently
reconstructs pre-edit counts on training. It shows 1,970/2,050
spilled pair visits on multiplicities ≥8 and 217 singleton
two-byte codes on two affected blocks, both in range. Keeping
128 spare cells for spans over two cuts raw spilled visits
to 1,112 but increases spilled slots from 128 to 437.
This is a coverage upper bound. Price the additional allocation
branch at every insertion, and the resulting head cost.

**F27e before detailed placement.** Before any new decoder
implementation replay keeping edits, leaving them, bypassing
empty appends, bypassing both empty and single-byte appends
and reserving short addresses for frequent future arrivals.
Compute exact page counts and source residues on training
using only F2 pre-edit counts to plan online reservation. Expect
the no-return zero case to promote 4,856 visits before exact
suffix effects, the two-alias case 4,710. At most 5% should fall
in the exact suffix. Expect some spare-slot rules to lower the
number of exceptional visits yet increase the cost once every
insertion pays the guard. Include the original failed-block
traffic deficit in the accounting. Disallow a full 128 B copy
of uninitialized bytes or a short class store beyond the legal
address space. Never infer a program length or a stop from use
count. Keep the original u16 stop and RLE1 identity on refusal.

## F27e training results and F28 price rule, 10:06 UTC

All 28 [placements](results/f27/placements-train.json) agree
in D and J using the original F2 data. Empty predicts 4,856
short-head visits with 136 in the exact suffix, both aliases
4,710 and 132, as forecast. These use the true surviving byte
of each one-byte edit, looked up in the independent oracle for
the count. Implementations would see only the edit payload.
The [page ledger](band_paths.py) uses real post-edit positions,
including empty visits. A short travelling via a head can move
a later LONG into, or out of, the exact suffix. CRC is unchanged.

**F28 before ranking.** Expect the best training increment on
the weaker layout in +0.005 to +0.060 ms. Start from Offset in
F18. No credit for unsent work outside the selected subset.
Compare all occupancy policies with the same native stop. Do
not credit fewer allocations without an actual skipped entry.
Charge the positive increase in page slots, exact suffix calls
and work, full extra writes including overstore, all short head
payloads and the newly necessary packed table pressure. Restore
the original charges for any edit returns from a formerly
abandoned block. Credit only the actual returns that disappear.
Charge 60% of a miss per promoted visit on fast pages, 100%
as adverse. Use the original 85% weighting on recoverable work.
No assumed branch predictor effect of deleting the whole pass.
Use the complete opportunity on newly admitted blocks for the
optimistic ceiling. Reject any rule that would depend on using
future frequencies, bypass the original refusal or have to
modify an unsafe path.

Use the smaller D/J training increment for selection. Rank by
best representative of each distinct editing strategy. Caps,
thresholds, branch spellings and handling empty alone versus
both aliases are alternatives within a strategy. Break exact
ties by lower peak storage then name. Take the strongest two
strategies. Add a third if positive and within 0.025 ms of the
best, or if it beats both in the full changed-outcome case.
Require a concrete safe mechanism and a testable rollback.
No second chance based on held. Fallback and the independent
chunks are correctness and cost sensitivity, no positive credit
against the Wikidata objective. The D reference has passed all
three streams. Require J and exact rechecks of the full F2
placement ledger before construction. One physical pin remains.

## F23 final, F26 paths and F27d check, 10:18 UTC

[All twelve](results/f23/exact.json) F23 builds agree on
every input, witness and mutation. The [leader](PAGES.md)
is LB64 on every split and layout, in range at +0.13384
held incremental x4 ms. The full model then gives +0.840
and +0.597 with stress −0.644 and −1.002. These compare
with Offset, without assuming the separate Compact change.
The F26 combination loses even more in J than D. A single
extra instruction on the full short group consumes most of
its proposed saving. [All six static comparisons](EXTENTS.md)
are negative. Finish the remaining exact checks.

At a60552acc7 the [observer](results/f27/band-checks.jsonl)
matched every F2 training ID and all three streams D/J.
c07 and c06 have 968,860 of 1,027,281 and 920,643 of
974,367 pair overflow visits at multiplicity ≥8. Singleton
pairs on affected Programs average 148 and 143. The three
F27d forecasts hold. Reserving 256 coordinates for bands
larger than four reduces exposures by more than 3/4 on both
chunks. The [training replay](DECLINES.md) using the new
observer independently reproduces the original projections.

## F28 selection and F29 freeze, 10:18 UTC

The [price ledger](SPILL-PRICES.md) and [audit](results/f28/audit.txt)
price 59 policies in seven families. The two leading strategies
on weaker training are Heads1024, +0.02349 ms, and OmitPair,
+0.00686 ms. The best meets the forecast. The next alternative
Masked loses 0.00018 ms and cannot win under the higher exposure
assumption. The cheapest reservation scheme loses 0.02453 ms.
Build exactly Heads1024 and OmitPair. No combination with LB64
or Compact in this round. The study's one submission remains
#4101 at the original reviewed-candidate pin, awaiting review.

**F29 before held placement and implementation.** Expect
113–116 of 116 held Programs active with Heads1024, all
116 with OmitPair, no decrease from the original 106. Predict
0 to +4 percentage points in read and product coverage over
Offset. Every guard must preserve original acceptance, exact
edges and CRC on refusal, even when the real width or stop
violates that prediction. Held is never used for selection.
For external streams expect more than a hundred thousand fast
short-head exits in at least half the c07 to c00 runs for
OmitPair. Count their cost separately. No credit toward the
Wikidata goal.

Expect continuing groups, exact suffix, CRC, seed and insertion
paths unchanged in cost, 61 / 63 slots for a full short group.
Predict +3 to +10 slots per short head from the unused head.
Predict the cap to lead and the best weaker held increment
in −0.04 to +0.06 ms. Reproduce actual old and new page paths,
heads, acceptance, use of empty and single byte codes and final
marks for all Wikidata blocks. Use only charges in F28. Debit
any excess over paper in preparation, hot loops, surrounding
logic, earlier insertion, edit, redirection and CRC. Give no
extra credit on a better result. Use full-unit debits before
the unchanged conservative discount on savings. An unknown
branch or missing cost prevents qualification. Retain the
20% read and product gates. Require positive total and positive
increment on both splits D/J. Report stress and the high miss
case. No i9 performance inference from compiler output.

Check both layouts, AOT and portable, all ten streams including
x4, all 425 mutations and original boundary cases. Exercise
short heads of width 0 through 16, repeated use, near-full
bands, both sides of the cap, ordinary and exact suffix,
rollback on a logical stop after aliases and cold retry.
Keep the same refusal, error, bytes and CRC. No modification
of unsafe code, no layout-specific tuning or chase field.
The editor must remain independent of untrusted frequency.

The [second F26 candidate](results/f26/s64-exact.json)
also matched across ten streams and four builds. S64 counted
1,033,015 lines on Wikidata without a new extent record.
The combined variant is still under exact test.

## F29 held replay and producer accounting, 10:33 UTC

[Held prices](results/f29/held.tsv) reproduce F28 on training
and place **both** arms at 116 active Programs, 41.481% fewer
CRC reads and 38.092% fewer products on held. These and the
[ideal comparisons](results/f27/base-held.json) are in range.
The ranking forecast misses at this stage. The smaller layout
favours OmitPair +0.03877 ms over Heads1024 +0.03527, before
compiler effects. Both remain positive even in the higher
exposure scenario. Repeating the [control reconstruction](spill_counts.py)
in D/J matched every active control event for every covered
Wikidata block. [Predictions](results/f29/expected-wikidata.json)
are 16,611 and 17,554 fast short heads among 13,525,480 held
visits, about 1 in 814 and 1 in 771. OmitPair needs only
2,180 short records vs 4,179 for Heads1024. Both also prepare
35,703 real LONG records on held.

Both assertion-enabled observers pass the hand-built tests.
These include 298 stop variants, a multi-hit row, both sides of
the cap, 4,095 empty returns vs refusal on 4,096 and 2,989
page cases including one-page use of all 510 actions. Check
all release configurations and candidate counters before any
decision. #4101 remains open on the exact SHA, eight successful
CI workflows and no review as of 10:31. No grant.

**F29 accounting supplement.** In the first two unobserved
Heads1024 listings the short record goes through a stack buffer.
Four vector stores initialize the last 112 bytes, with 16
bytes of overlap. One store supplies the prefix. Four full
loads feed the real destination. This is extra work beyond
F28. Use the existing hot load and local copy prices on 128
extra read bytes and 144 extra written bytes per short head
if this lowering is present. Keep the normal 16-byte source
access. No free dependency benefit. Check individual loads
overlapping more than one producing store and report a separate
exposure case at one miss per affected record. Count success
paths on short, small, raw and edited wide records, including
final entry, and use the worst positive increase on setup.
F28 reserved five issued instructions per copy into a short
head, plus six per new physical record. Compare a new record
with the complete cost of producing the original unused head
and include the explicit slot work just once. On older holes
debit only the increase over the fixed budget. Charge separately
any recurring code expansion on unrelated LONG records.

Before enumerating the capture and editor paths, the redirection
loop in the first D listing looks longer than the old
10+14 slots. Charge any excess on all actual *additional*
inspections and placements. For former successes take only
positive differences over the old compiled path. OmitPair
must delete the loop and save at least the priced slots on
the deleted inspections, returns and pair appends, net of its
budgeted checks. Do not increase credit for longer old paths.
Use the actual last row and refusal, including sparse retry if
present. Include the call boundaries. Predict no new hot helper
calls and a shortfall on at least one producer budget. Keep
the original decision rule.

## F26 final and F29 first full lowerings, 10:47 UTC

The [recheck](results/f26/audit.txt) proves all twelve F26
decisions from the earlier static cells. The raw equality test
initially failed on four extra comparison fields added after all
arms completed. The [auditor](tail_verify.py) independently
calculates them as well. Every candidate loses in both layouts,
both splits. The best held minimum is D32Q at −0.016615 ms.
All ten streams, bounds and mutation results agree.

The [four F29 listings](results/f29/arms.jsonl) remove no
unpriced work. Each original page, exact suffix and record body
agrees after relocation. Same insert, seed, marked and generic
CRC paths by the cost rule. The initial path check found different
PCs on the generic CRC cycle in OmitPair. The relative branch
target and every instruction match. Symbol slices omit trailing
alignment INT3 bytes from objdump's full listing. Those padding
instructions never lie on these paths. All four stack reloads
combine more than one prior store. My initial check expected
three, missing the overlap in the final 32-byte reload. The
[extractor](spill_lowering.py) now checks every producer byte.
The unused-head comparison grows by 14/16 D/J recurring, and
12/15 at exit. Ordinary real LONG records also grow by four
and five slots. Both forecasts missed. The assembly also
shows different capture paths depending on initial overflow.
Enforcing a consistent outcome of both success tests removes
an impossible path through the refusal arm.

[Heads1024](results/f29/heads1024-static.json) still has
+0.01722 / +0.00603 ms training and +0.04267 / +0.01336 held
increment vs Offset. Its weaker held increment turns into
−0.00359 at full exposure or −0.01425 when one additional
miss-equivalent is paid on each record staged through a stack
temporary. [OmitPair](results/f29/omitpair-upper.json) has
an upper limit of −0.00695 ms on training J, even before
charging any excess work inside the modified RLE1 editor.
It cannot survive the frozen rule. The return walk deletion
is real and covers all 103,326 and 83,894 budgeted slots
on training and held. Its first alias and stop estimates may
have been too cheap too. The unobserved OmitPair build reports
an unused LONG import after deleting the pass. It is still
used in verification. Preserve these exact binaries.

**F29 next.** Finish every exact test for both policies.
For the remaining changed editor check the actual slot and
stop paths and where register allocation changes other work.
If exact costing of other changes is unsupported, retain the
optimistic bound and the rejection. Never fill gaps with a
positive estimate. The cap needs no modified editor and its
complete decision still depends on exactness. Two first D
Wikidata comparisons agree field for field, 31,894 entries
each. Independent D/J projections also agree on the first
five external streams, with over a million OmitPair exits
per stream. No open flags at the 10:30 frontier refresh.

## F30 information already in an RLE1 hit, 10:47 UTC

**Before any new geometry or observer.** F24 put 97.67% of
continued training visits on words used more than four times.
F11 found only 61 raw words wider than 128 bytes with interior
quartets, yet F2 saw 1,624 edited words over 128. These need
not share their actual count transitions. A count arriving
from an earlier edge can differ at the same code. We must
distinguish a repeated source, a repeated ordered list of
operations on that source and a repeated final byte string.

On the training split alone, compare these ceilings, the
true recovered volume of adjacent repeated edits and the mass
of raw seeds with zero or one final visit. Project only from
original occurrence counts, old IDs, true lengths and the
independent raw output first. Expect over 50% of edited
129+ bytes to share their source and exact result with a prior
edit, at least 25% with the immediately preceding edited row.
Expect fewer than 20% of 129+ visits but 5–40% of distinct
129+ seeds to have final use zero or one, including new
edits. Check the same tests on c07/c06 for cost transfer.
A separate safe observer should then record actual hit lists,
first and total source multiplicities and adjacent equality.
Expect single-hit, repeated 129+ results to explain at least
half the proposed adjacent saving. Do not assume this for
correctness. Never replace a row on the basis of a hash, an
estimated frequency or a matching source alone.

An eligible change must preserve each original guard and
rollback, including logical append pressure. Price every
examination, source and payload, and any extra branch at
spelling or CRC. Distinguish an edit produced once from
each of its visits and from raw seeds later lost. In
particular credit no saving at emission just because an
edited descriptor can be shared. Use the same initial
Offset control as F29. No new holdings, no peer, no attempt
on any previously stopped mechanism.

## F29 second upper bound and F30 first comparison, 11:01 UTC

OmitPair fails on training J even before charging the loop
and pre-application checks. The focused [editor](spill_edit.py)
found another 6,642 / 4,701 excess slots on training,
3,866 / 2,848 on held. The comparison omits those earlier
checks and capacity growth. A bounds-failure alternate set
a byte to one before a test for zero. Discard that impossible
success. The J backedge included alignment, so identify the
first branch after it rather than assume a 24-byte limit.
Prices on training J reach [−0.00717 ms](results/f29/omitpair-static.json).
No positive saving can be booked from this bound. The cap has
now passed the [two D checks](results/f29/heads1024-d.json)
on every stream and mutation. J and both OmitPair checks continue.

**F30 first comparison.** On Wikidata training the 1,624
large edits come from 61 originals. Of 649,729 bytes,
625,400 have an earlier equal value and source. 623,000
have the immediately preceding value and source. Those
fractions exceed 50 and 25 percent. Low-use seeds account
for 2,496 of 9,630 entries and 2,435 of 203,531 visits.
A first comparison of D hit lists matches the adjacent
623,000 bytes with *single*, interior operations on
consecutive rows. Of 6,370 edits of any width, 5,903 use
the preceding source, 5,836 share that source and value
and only 4,979 share the exact operations. Source and
positions alone fail in 67 adjacent examples. On c07
only 42,129 of 152,793 adjacent equal large bytes use
one operation, a clear miss on transfer. On c06, 61,975
of 107,700 do. Await the J observer for confirmation.

**F30b before another oracle.** A zero count consumes a
byte and inserts none, irrespective of the incoming run
letter after validation. Expect this to explain most
(at least half) of the 857 equal-result disagreements
in the training operation comparison. Reconstruct the
actual counts independently from the raw dictionary or
the trace plus an exact source witness. Verify positions
and letters as well. Also expect over half the repeated
large hits to have three following source bytes before the
edge ends. The disjoint-quartet test would then be a local
decision. Keep the original guards for any trial unless a
separate proof and a full charge beat a post-guard scheme.
Do not count shortening raw-span pressure, the output copy
or the final CRC twice. Continue with the same source,
ordered split and one pending independent review.

## F29 cap verified, F30 training confirmed, 11:10 UTC

Heads1024 passes all [four exact checks](results/f29/heads1024-exact.json),
including x4 with 928 of the 932 captured Programs active.
The differential runner matches all 5,681 blocks and 425
mutations per configuration. [Second calculation](spill_verify.py)
confirms the cap meets the static rule and the forecasts of
admission, coverage, held improvement and external overflow.
Its first run identified an absent bound label in the earlier
static file. Reproduced that file with only the new false
label, then verified every other field unchanged. See
[Overflow](OVERFLOW.md). This thin result loses under higher
exposure. Finish the OmitPair exact tests and report even
though its rejection on J training already stands.

[Two control builds](results/f30/hits.jsonl) confirm each
other's hit lists on Wikidata and the two external streams.
[Repeated edits](REPEATS.md) separates the 647,721 repeated
LONG tape bytes on all accepted training Programs from the
622,117 in Programs actually using Offset. In the latter
population the saving ceiling includes 37,905 weighted CRC
vectors on 601,503 duplicate seed bytes and 1,446 final
products, or 77,256 polynomial products altogether. The
[D source replay](value_counts.py) separately explains all
857 equal-result disagreements by ignored zero-count letters.
1,355 of the 1,557 repeated large hits have at least three
subsequent bytes in the same source. Both F30b forecasts met
in this first layout. Correctness still needs the full guards.

**Next.** Confirm the value replay in J, count the ordinary
editor work and price the replacement strategies. Fix a new
choice before editing decoder code or opening new held counts.
Include an option using the exact first interior operation,
one testing a complete sequence, one normalizing zero letters,
and one using length alone as a gate. Check every logical stop
and rollback, even after a long streak. Do not add coverage
from the overflow treatment. No new time sample. #4101 is
unchanged at 2622ecdb078c with eight successful workflow runs
and no review, checked at 10:59. The research lease remains
live and separate.

## F30c before counting the baseline editor, 11:12 UTC

[349bc178c](https://github.com/lmmx/mibz2/commit/349bc178c1cf98e80344818750450cf45de03f3c)
records the two forecasts and initial results. For the paid
editor compare both F17 Offset AOT binaries. The previous
[partial comparison](spill_edit.py) covered the suffix
choices and source lookup but omitted the count application
loop, including the cold bounds exits. The first source and
D listing show separate paths for no intervening copy, a
count of 0, 1 or more than 1, and the final operation.
Enumerate those classes through the first common tail,
including the final-row exception. Mark the two append
helpers and any copy or fill call. Exclude growth and
refusal, keep the caller's cost only. Never grant any new
credit for fewer allocations or capacity.

Forecast at least 130 ordinary issued instructions per
training command under this convention, with the two
layouts within 15% of each other. Expect more than half
of the full issued budget to belong to repeated commands
using exact matching. Only a fraction is avoidable. Every
edge store, length check, stop, previous value and rollback
entry remains. Keep the common ordered-search and original
guard work separately. An unknown additional cost in a
selected arm cannot earn credit. Prepare a charge against
all repeated and non-repeated users on the training split,
including setup of dead words and any extra offset pressure.

## F30c result and F31 before prices, 11:17 UTC

The [fourteen routes](results/f30/editor.json) partition entry,
source, processing, continuing or final row, and the two slot
types. They include the call site for every recurring memcpy,
memset and vector append. The hit loop alone ranges from 43 to
83 slots in D, 44 to 86 in J. [All training](results/f30/body-train.json)
gives 184.88 and 194.09 mean instructions per command. Exact
adjacent matches cover 79.07% and 79.02% as counted. All F30c
forecasts met. Both [pre-edit source witnesses](results/f30/values.jsonl)
and every replay agree. The c07 and c06 differences of 5,667
and 5,949 equal outputs with different operations all have the
same explanation, a zero count. All 857 extra hits on training
produce empty words.

**F31 frozen ranking method.** Start with the existing F18
Offset, without any cap, page or CRC change. Price at least
twenty distinct strategies using only training scripts and
sources. Charge each lookup on a nonmatch and on the first
command as well, all metadata, skipped-end checks, alignment
changes, any repeated proof of equality and any rollback
work. One source does not imply one answer. Compare exact
orders and positions, or final bytes, without probabilistic
equality. Every original hit validation must still hold. No
recovery of the four fallback Programs in training. No change
to ordinary admission. Preserve every logical edit, including
refusal after the limit and exactly one logged edge per row.

Value ordinary edit-loop work using the F30c caller counts and
the prior byte rates, with a reserved 30 issued slots per saved
row for the edge log, length, logical stop and ordinary loop.
Include no savings from the internals of a helper beyond its
priced copy payload. Credit only actual physical slot savings,
initialized heads, and edited-seed work on fast Programs. No
credit for allocation or raw seed time. Cap positive savings
at 85%, as in F28. Apply all new costs without a discount,
including detection, alias pressure and branch exposure.
Use the same 0.60 miss cost and high case of 1.00, plus a
separate gross stress on the full ledger. A pre-application
or validation change needs explicit protection against compiler
drift. Include a reserve on every relevant row, then debit
excess in a later screen. Require positive total and positive
increment on D and J, and no lost read or product coverage.

Expect over half the best-case opportunity to come from the
editor and its payload. Expect a streaming singleton treatment
with zero ignored to be among the best three strategies. The
best weaker training increment over Offset should be +0.02
to +0.13 ms. Rank each distinct strategy by the weaker layout,
then stronger, then lower scratch, then ID. Take the best two
eligible strategies and a third only if its weaker increment
is at least 85% of the best and still positive at full miss
exposure. Publish prices and selection before any trial. Keep
the held test closed until then. Report the external probe
costs separately. One existing i9 submission remains unchanged.

## F31 choice and F32 freeze, 11:25 UTC

[42 options](REUSE-PRICES.md), nine strategies. The weaker
training estimates are +0.06520 NextZero, +0.06510 OneElseFull
and +0.06444 PriorZero, ms beyond Offset on x4. All three
meet the frozen selection rule. The editor and payload give
59.5% of the first opportunity. The initial independent
[auditor](reuse_audit.py) printed the first 90 costs, then
stopped on an absent key for zero removed products. c07
and c06 both have zero. Fixed only the report to print
zero, repeated the audit and confirmed all 96 cells, the
top three physical counts and the ranking. The first two D
[OmitPair binary checks](results/f29/omitpair-d.json) also
match all ten streams and 425 mutations.

**F32 before held counts or code.** Build only NextZero,
OneElseFull and PriorZero. Apply to the same F17 Offset,
maintaining the full separate return walk and physical
placement of each original short return. Expect the number
of physical pairs to drop by 65–95% of edited rows on held.
Forecast unchanged final lengths and marks, no lost active
Program, no read change, and 0.1 to 1.2 percentage points
more product coverage on held. Expect at least one of the
three to save more than 20,000 polynomial products on held,
and the mixed case to save the most physical slots across
the eight external streams. Keep the earlier cost rates.
Every decline, corruption and rollback must agree with
stock, including late decline after matched operations.

Forecast the same page, exact, record, raw seal, seed and
CRC costs. The previous command key can extend the lifetime
of state more than the post-commit loop. Expect one repeat
path below 75 issued instructions per additional one-hit row,
and at least one of the three above budget on unmatched work.
The weaker held increment of the leader should be positive
and less than +0.10 ms after compiler charges. To survive,
require positive total and increment on training and held
in both layouts and no lost coverage. Report the high case
and stress. Do not increase credit from any unexpected
instruction reduction. Account separately for the retained
work before applying edits, the ordinary non-reused branch,
the repeat branch and changes elsewhere. Use the F31 reserves
for the corresponding rows. If allocations, earlier searches,
guard work or an unpriced helper introduce a material unknown,
identify the remaining budget and leave it unqualified.

For each, require the same ten fixtures, each block and x4,
mutants, edges, refusal and capacity cases under both layouts
and both AOT and portable. Compare tape and seed savings from
a pre-edit oracle with actual physical counts on every row
of the block report. Assert actual byte and length identities
at every use. Include mixed multi-hit near-matches, incoming
letters at zero and positive counts, changing row numbers,
long counts, a hit after a repeat, the logical stop, cold
recovery and a final guard failure. Ordinary checked Rust
only. No change to the one pending hardware comparison.

## F29 final and F32 first checks, 11:41 UTC

All eight F29 binaries agree on every stream and perturbation.
The [final decision](results/f29/decision.json) and separate
[audit](results/f29/f29-audit.txt) confirm the earlier cap result
and the rejection of OmitPair. No reranking.

The three F32 debug runs pass the new 6,720 cases, 298
stop/retry cases, 4,095 versus 4,096, and 452 earlier bounds.
The [held proposal prices](results/f31/held.tsv) save 4,290
or 4,565 of 5,095 pairs and 80,995 or 101,246 polynomial
products. The mixed list now leads. Both forecasts of volume
met. The first NextZero D [Wikidata check](results/f32/nextzero-wikidata-d-aot.json)
matches all 431 blocks, 12,026 count operations and 11,465
commands. The first fixture selector accepted only c07
through c05. Extended it with the same frozen SHA-256 values
as F13, F17, F20, F23 and F26, then ran the three original
observers on the six remaining probes. Continue checking.

NextZero D has 42 matching compiled functions outside its
editor. The graph extractor first misread an indirect jump
as a PC. It now retains a symbolic operand there. It also
found an impossible bounds path returning to successful
code after setting the failed predicate, and a cold jump from
growth to the commit. The recurring work excludes both.
First repeat costs at most 71 issues returning to the probe
and 80 including a conservative exit. Ordinary and probe
excess together are 37,548 on training and 35,456 held.

**F32 earlier charge before the graph comparison.** The D
branch lists have 292 and 291 branches or calls before the
start PC. This alone cannot establish similar costs because
some loops are frequent. Align from entry to the edit start,
including out-of-order blocks used by validation. Compare
successful paths with all steps through each conditional
jump. Charge a conservative upper bound by loop and command
population. If a loop can cost more, count or bound its
traversals on the trace. Expect an excess beyond the earlier
12-per-hit reserve in one or more builds. Cover the common
success epilogue too. No credit for a reduction above the
original ceiling. Unmatched paths cannot yield a positive
decision unless charged in full.
The first pre-edit match (NextZero) gives a positive
loop cost on J for the first binary search. An active
byte has at least one aa band, so 21,261 held bands times
20 steps gives a loose 425,220. Expect below 200,000 actual
steps, positive earlier overrun on J and no earlier overrun
on D. Count reference trips for each search, intersection,
band, local seek, guard and inserted hit, retaining only
Programs with successful capture. Compare every F30 hit
record and original field to prevent substitution of another
path. No time source or counter read.
## F32 in progress, 11:58 UTC

The normalized pre-edit CFGs of the first two builds
agree over 197 parts, 89 return edges at 49 control sites.
All 42 compared functions outside edited_length agree.
OneElseFull has an 11-instruction recurring list comparison
in D and J. Charge a full comparison for the length of each
attempt even if an earlier range or row test could reject it.
Body overrun on held D / J is 41,580 / 50,957 issued slots.
The D census reports 58,297 low cmp2 steps on held, below the
200,000 forecast. Await the J corroboration before the debit.
Both NextZero D transcripts agree on all ten streams, all
mutations and all cost fields.

PriorZero D has two entry points back into the command
and the compiler put Vec append and resize into helpers.
The first extractor stopped on the third append call.
Both helper bodies are available in the same binary. Price
their actual successful no-growth paths including call,
return, stack and library call sites, because their old
inlined costs were already included. Charge the longer
incoming route even after a match, with the most expensive
terminal epilogue. Assign the existing start, retain and
stop reserves for a physical or skipped row to that row.
Assign all probe reserves to the alias budget including
comparisons that failed. Do not move excess allowance back
to ordinary rows. Expect a more expensive retained body,
including comparisons with the previous command. If the
ordinary route remains unaccounted, give no verdict.
## F33 before inspecting follower frequencies, 12:01 UTC

Prior evidence includes packed-pair-walk-l3 (construction
budget 0.75 ns/row), piecewise-pair-composition (1.69 rows per
Q1 piece), ordered-phrase-column, the fallback experiment that
folds by letter, twins, sibling tags and Astra C's 18 November
forced paths. Keep every chase step. A different question is
whether a post-edit ID predicts another ID or literal run
inside a single Program page. For a LONG shorter than its
head, the following payload might already fit in the same
128-byte copy. For a continuing LONG, a predictable follower
could join the skipped CRC range. Tests must beat the existing
copy dispatch after checking the right boundary. No row maps,
neighbour ranks, reads of earlier output at decode time,
installation passes or changes to the original chase.

First give an oracle, unavailable to an implementation, the
best single successor per ID within each block. Run this on
the 117 training Programs, plus c07 and c06 as external probes,
on D and J. Count real text neighbours in the correct page,
distinguish repeated sources from singulars, and require the
F17 active group counts. No credits for inter-page pairs.
Expect over half the grouped LONGs to have an in-page short
neighbour, under 30% to have a universally predictable
successor at a repeated source, an ex-post modal successor
rate below 70% among repeated LONG visits and fewer than 15%
of all LONGs eligible for a single fixed four-literal suffix
per source. Also count the best case before a LONG and among
shorts. Test multiple-word suffixes only with complete matches.

Price plausible certificates only if the ideal suppression
beats a two-instruction test per probed LONG or identifies
a high-coverage all-short family. Otherwise keep these as
zero-cost ceilings, and use the results to choose the next
lot of 20 or more. Never build the oracle. No held choices.
## F32 static check and F33a, 12:07 UTC

Independent arithmetic from saved paths gives weaker training
and held increments in ms of 0.06206 / 0.05563 for NextZero,
0.05695 / 0.06276 for OneElseFull and 0.04926 / 0.04249 for
PriorZero. Priors include both helper bodies. All six compiled
comparisons stay positive in the central model and negative in
the adverse total. Both layouts reproduce the full reference
guard census. NextZero has a 71 / 73 repeat, fulfilling the
under-75 prediction. The isolated J earlier-loop deficit for
OneElseFull is 157,636 instructions on held. The code and
pricing decisions are frozen. Exact checks still in progress.

F33a meets all four forecasts. Of 776,661 active grouped
LONGs, 525,808 have an in-page short next. The uniform
repeated count is 122,346. The repeated modal ceiling is
511,213 of 770,816 and the best constant four-literal suffix
per ID reaches 23,029. 361,421 modal pairs fit the same
128-byte head. At two issues per tested LONG, 361,421
even at eight short instructions each clear the probe.
This merits a closer look. No credits for overlapping pairs.

**F33b before observing band endpoints.** On the stock
program construct a temporary verification witness for
first, middle, last target codes of each band after
restoration of the links. Verify link restoration, all source
positions, monotone target rows, target codes, and the
whole ordered text of visits. Restrict the next analysis
to training plus c07 and c06. For a raw LONG shorter than
128, a row sample fits the unused second half of the old
descriptor. Expect one first-band sample to reach at least
190,000 but less than 360,000 matches within an existing head,
at least 40,000 being LONG pairs. A cheap equality test must
cover both the page end and the actual ID. Every miss keeps
all visits. Expect lower repeated-pair rates on external
admissions. If the mode beats the sample by over a third,
also price two samples and one tournament. No duplicate
credit for a second skipped follower on an adjacent pair.
Do not change the chase, RLE1 decision or CRC polynomial.
## Checkpoint, 12:11 UTC

[NextZero](results/f32/nextzero-exact.json) verified all four
builds and [OneElseFull D AOT](results/f32/oneelsefull-d-aot.txt)
has passed the same checks. The audit reproduces all twelve
static cells. [F32 method and costs](REUSE.md). Next, finish
the remaining exactness comparisons, inspect the held-back
band-sample observer on the development split and price the
work of recognizing and consuming a neighbour without adding
another scan. Independent review still pending on #4101 at
2622ecdb078c. No new i9 attempt and no elapsed measurements.
## F33b and prospective F33c, 12:19 UTC

The two stock observers agree on every code, every edit and
every band of the three development inputs. The follower
reader initially reached c06 J 0345 before that sample had
been written, so only read it after full observer success.
On 776,661 grouped starts the first sample gets 303,673
matches including 79,190 LONG followers. Both forecasts
hold. Removing overlap leaves 264,221. Midpoint of the
first band gets 321,443 including 85,340 LONGs and retains
280,667. Midpoint of the biggest band gets 339,312, at a
cost. The mode is under one-third better than first. No
tournament required. The two external samples hit 2,086 of
6,020 and 20,231 of 65,794, below training. All costs must
include the first sample even if it does not fit the head.

**F33c before tracing changed page boundaries.** For a
single midpoint after a raw medium LONG, expect the greedy
projection to be within 1% of 280,667. Expect to remove at
least 75,000 grouped LONGs but to change exact suffix counts
on at least one block. The number of CRC marks and content
of every CRC tile must stay unchanged even if the mark moves
to another exit slot. Recompute the unmodified route histogram
on each block. Verify altered routes separately with a plain
word-by-word walk. Count multiple followers only if every
ID matches, no page crossing, no overlap, no mark suppressed.
Use a limit on the combined length of at most 128. Never
charge two credits for the same current visit. If the gain
at free recognition and the old D / J path weights is under
five instructions per original grouped LONG, stop designs
requiring a six-instruction test at every LONG and look for
cheaper transfer. No held selection.
## F33c result and F34 prices before ranking, 12:25 UTC

The [greedy reference](follow_reference.py) and the independent
[grouped accounting](follow_walk.py) agree across layouts.
Suppressing one follower in the original 128-byte space changes
280,590 visits against the earlier 280,667 (−77), including
82,440 LONGs and 81,421 fewer actual grouped heads. Every active
training Program changes an exact suffix count. The path change
before charging recognition corresponds to 6.973 / 7.144 issues
per original grouped LONG. A fixed two-followers policy still
clears five issues. The first sample, midpoint, end, largest band
and last inserted band are distinct estimates. Use no empirical
certificate of universal agreement.

**F34 freeze.** Expect the best paid increment in the lower
training layout between −0.15 and +0.05 ms. Expect selective
sampling to beat unconditional preparation and at least one
of the two-code families to lose against the single ID. Use
the completed F18 Offset as the parent. Require the full block
decision, exact path and paid output reads and polynomial counts
to stay unchanged. Classify altered exact suffix lengths and
call counts directly on the new pages. Charge each positive
increase, no credit for reductions outside the grouped paths.
Use 85% on the reduction in the D and J route instruction
totals, plus the previously charged 0.10 miss per displaced
grouped exit. Do not add the old 20.49 ordering cycles.
The other ceiling gives full prior cost of a short and a
LONG to each skipped visit. Cap realistic credit there.

Charge every lookup and access to already-restored links
at the cost-map's interleaved L1 / L2 / L3 rates for the
actual link footprint. This is an optimistic scheduling
assumption. Report a serial sensitivity with the unshared
hop rate. Include formation at seal on rejected blocks,
guard, width tests, copy, changed source layout, split and
line movement, preparation of holes, comparisons on visited
heads, marks and code reads, and new unpredictable outcomes
at 0.60 misses per exposure or 1.00 adverse. Keep the
90% / 125% aggregate stress. Price a test in every head of
its intended class even if no prediction succeeds.

Rank by the smaller training D / J increment, tie break by
the other layout, then less added space and name. Compare
at least 20 proposals. Choose the top two distinct safe
consumer layouts even if negative within 0.20 ms when a
real lowering check could resolve the gap. Add a third only
if positive on both, within 0.02 ms of the best and exposing a
different consumer. No build when positive recovery would
require beating the ceiling. No new proposal based on held
counts. Require positive complete and incremental savings
in both splits and layouts after compiler charges to survive,
and every checked field identical to its projection. No
second i9 attempt. While cells are compiled, follow the
remaining specific bottleneck exposed in this comparison.
## F34 result and F35 precommit, 12:37 UTC

[47 prices](FOLLOW-PRICES.md) and their
[arithmetic check](results/f34/initial-audit.txt) select Many
and Look8. The leader is −0.1274 ms on training D, in range.
Selective sampling beats Index. Both two-code families
lose to it. No third qualifies. Sixteen would repeat the
Many consumer. The first pass of the arithmetic checker
assumed all path keys included a repetition count. Accept
the direct two-part terminal keys and take their explicit
cost. The data and ranking are unchanged.

**F35 freeze before held counts and implementation.** Expect
both to remain negative in both layouts and splits after
lowering. Expect the weaker training increment for each to
be between −0.70 and −0.05 ms. Expect the narrower filter
to do fewer than 4,000 pairs of lookups and skip at least
40,000 LONGs on held. Expect Look8 to skip 1.5 to 3 times
as many total visits on held as Many. Require exact projected
per-block visits and assignment counts in both code layouts,
every approved path and every fallback, public API, all
boundaries, x4 and all malformed inputs. Force near misses,
page-final probes, joined lengths up to and including 128,
empty aliases, already edited targets and transitions into
continued words. No new unsafe.

Replace the proposed consumer instruction count with the
actual difference at the new path frequencies, counting all
exits, entry or terminal changes, marks and continuations.
No credit for new paths being cheaper than estimated except
in place of a corresponding charge. Keep charges outside
those paths, including the optimistic interleaved lookup
assumption, and add any unbudgeted source work. Keep raw
and corrected totals and serial-hop sensitivity. Positive
increment and positive total required in every Wikidata
cell with the same exactness and compiler guards as F23.
No hardware retest. If this fails, quantify the cost of
the branch or extra arithmetic that still remains. Follow
the highest residual in the producer to consumer transfer.

F32 AOT verification has now completed for all three.
Portable PriorZero and the remaining debug check are still
running. The price list precedes the first F35 decoder change.
## F35 coverage and earlier final checks, 12:48 UTC

The paired [F34 receipts](results/f34/full-audit.txt) reproduce
all training, held and external prices. Held Many uses 1,753
pairs of link reads and skips 40,223 LONGs, just 223 over the
floor. Look8 skips 225,791 / 80,131 = 2.82 times the total
visits. All three count forecasts hold. Both increments are
negative before compiler charges. The unobserved Many D
page uses 6,901,221 additional instructions on the new
mix versus 4,432,157 charged, from 133 routes. This is already
a stop in that cell. Still verify both arms, every layout and
non-page work. All nine original streams agree in both stock
observers. The count script initially imported the reference
name from the trial instead of the patch. Corrected the import
before generating projections.

[All 12 F32 exactness checks](results/f32/final-audit.txt)
now agree. The repeated-edit cases save 177,784, 184,392
and 177,784 commands of 226,680 on the external set. The
[additional F20 debug builds](results/f20/debug.txt) all met
their 352 + 14 + ignored x4 test forecast under the original
four-core quota. No elapsed measurements. #4101 remains
unreviewed at the approved CI head. Continue the static
decomposition, specifically work introduced in the ordinary
short seal and in other LONGs that never use the prediction.
## Owner-requested stop and preservation, 12:57 UTC

The [F35 static comparison](results/f35/static.json) finished
as the stop arrived. The weaker training increments are −0.454
and −0.597 ms. Both meet the negative range forecast and
fail the gain rule. Neither recovers its consumer work. Held J
increments are −0.488 and −0.664 ms. These estimates supersede
paper for the rejection decision only. Two Many D cells passed.
Both verification processes stopped with status 143 during Many J
compilation. No Look8 verification cell started. Preserve
[what did finish](results/f35/interrupted/README.md) and
[the exact continuation](HANDOFF.md). No further experimental
work. Earlier F20 handoff notes are now in [CRC-HANDOFF.md](CRC-HANDOFF.md).

The [preservation bundle](results/recovery/README.md) contains
patches, raw counts, transcripts and disassembly with SHA-256
manifests. The F29 capture parser now accepts an already loaded
instruction stream for the F35 comparison. The original F29
entry point still reads the same input. The existing independent
review PR #4101 remains at 2622ecdb078c and untouched. No
hardware attempt, production merge or release.
