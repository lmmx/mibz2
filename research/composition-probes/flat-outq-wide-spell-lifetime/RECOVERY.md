# Repair log for #3503 on 0.5.31

## 16 December, before the route witness

This is a carry of the original investigation. Leave the December 15 protocol,
elapsed effort, admission limits, results and independent review #6360317725
intact. No more samples of its candidate against 0.5.29. Withdraw the unearned
lent i9 registration from admission, preserve its exact bytes, and fix the
validation handshake and B5 record for reuse. No workstation spend, queue,
production edits, or new release claim.

The new release introduced a missing connection in the composition.
On 0.5.31, does the pool lifetime + 8 KiB page settlement part of the
**same** flat OutQ, register word and wide spelling stack actually run on
the paid direct route? Can it collapse the late plan and CRC into spelling?
The older adapter mutates the raw prefix, needs headroom, can re-invert,
and hands back an expanded vector. Direct placement needs exact sizes
before splitting the output. Its pool neither calls that method nor uses
the same scratch pool.

* First instrument the carried full stack on 0.5.31 without repairing
  direct dispatch. Count successful width, successful direct plans, live
  settlement, raw bytes reaching late RLE, edits, OSF raw bytes and bytes
  of the resize gap. An oracle that knew the exact edits, length and CRC
  during spelling could omit one late raw scan and one late CRC read.
  Measure these logical volumes separately. Existing #3473 measured an
  i9 win for hot settlement on the lending contract. #3489 and #3490
  caution against relocating copies and page faults. Only implement the
  adapter if direct reaches at least 90% of the decoded bytes through
  OSF, reaches no settlement there and has fewer than one edit per 100
  raw bytes. Preserve short buffer lifetime if at least 10% of raw volume
  is exposed to regrowth.
* Proposed repair if earned. Use the emitted OSF prefix as a **read-only**
  tape. Compute a running pair of length and CRC plus absolute raw edits
  on each hot page. A bounded seam is delayed. Keep bytes, spelling limit
  and the destination of each live tour page unchanged. Place runs once,
  after the exact prefix is granted. This charges page rescans, transitions,
  small repeated-byte fills and the sparse tape. It should remove two
  late reads of nearly the whole corpus, leave destination faults in
  placement, and admit positive excursions without shifting live words.
  Raw spelling and one placement copy remain. Count each separately.
* Controls are unmodified source 36f630fede3cc69cb7c5995becd1f69a59a372b8
  (0.5.31), #3567 spelling on that source and the carried full_wide
  without a direct adapter. Include a lifetime-only ablation of the
  direct adapter if earned. Isolate each build in target, default OSF,
  opt-level 3, fat LTO, one codegen unit, same toolchain and flags.
  Exercise decode_parallel returning Vec with threads=10 and only
  Machine::service_target substituted on this shared Xeon VM. Require
  observed width ten for Wikidata ×4, record genuine unforced dispatch
  at four as a guard. No topology or speed inference about an i9.
* Verify full output SHA-256 against independent bzip2, compare exact
  errors (kind, block and bit) with stock on corruptions, require all
  staged candidate library tests including seam cases. Preserve whole
  attempt fallback, CRC checks, input and output bounds. No new unsafe.
  Test failures block timing until corrected and rerun.
* One VM activation screen at most. Eight rotated/reversed paired rounds
  of whole ×4, three four-thread native ×1 guard rounds. Include allocation,
  scans, inversion, CRC, recovery and exact placement. Check length and
  full fold after each measured API. Report paired geometric ratios with
  two-sided Student log intervals, process wall, CPU, peak RSS and faults.
  Interference is possible under the shared four-CPU quota. No selective
  reruns. A material opportunity needs API ratio <=0.95 with upper 95%
  bound below unity vs stock, point ratios below unity vs both stronger
  controls, CPU <=1, RSS <=1.02, no correctness failure and no >2% native
  CPU regression. Otherwise stop unless the structural witness identifies
  a different missing connection before timing. Never use this screen to
  reverse the historical guard or award queue readiness.
* This integration check on the changed 0.5.31 route ends by 15:20 UTC
  on December 16, including the oracle and screen. Preserve raw records
  even on early stop. Further time in this lease is for documentation,
  validators and integration. The December 15 study stays closed.

## 14:27 UTC, structural gate

The [untimed carried witness](results/direct-carried.txt) at the 0.5.31
pin grants width ten, covers 838,790,648 of 838,826,228 raw bytes with OSF
(932 successful spells), sees 48,116 edits and zero calls arming the old
settlement path. The positive raw length gap on runs-route buffer reuse
is 445,486,340 bytes. This is a scheduling-dependent upper proxy for
reinitialization, not measured stores. All three projection conditions
and the lifetime threshold pass. Proceed with the two changes and their
separate ablation. The existing library still makes the first and last
CRC decisions. No supplied answers enter the adapter.

## Direct cursor proof and cost accounting

Consider the RLE1 parser that consumes a literal byte unless four equal
bytes start here. It then consumes those four plus a count and emits
four plus count copies. Let a be the first unconsumed **raw** byte and
d the one-past-last available raw byte. At each page start the edit
list describes exactly [0,a), the length is that prefix's logical size,
and the register is its uncomplemented stream CRC. Start with no edits,
length zero and register all ones.

Find all complete edits in [a,d) with the production scanner. At each
edit, fold the preceding literal span and the repeated byte directly
into the register, recording its absolute raw index. Every start strictly
below d−4 has all five bytes available. Let s be the first byte after
the last accepted edit, or a if none. The literal suffix extends safely
to max(s,d−4), with saturating subtraction. In particular a carry cannot
restart inside an edit whose count looks like the beginning of another
quartet. An unfinished quartet can begin exactly at d−4. Only the final
page accepts a complete remainder, and only after a successful parse.
This maintains the invariant for any sequence of cuts. On a terminal
failure or short orbit there has been no raw mutation. The ordinary
repeat, complete plan or whole recovery decide the bytes or error.
The existing spelling overrun signal can still request replay from the
retained run records with projection disabled.

The cursor feeds the exact same literal slices and run values in the
same order as the disjoint placement worker. Register complement happens
once. The worker checks all slice lengths and compares the projected
checksum with the stored block CRC. The count of a run fits u8, so a
259-byte local array suffices. Raw indices fit u32. At most 180,000 edits
per 900,000-byte block give at most 46,620,000 bytes of logical output,
well inside usize even on 32-bit targets. Logical growth never grows
the raw vector. The absolute list replaces the ordinary plan list.
One temporary list of local edits lives for a single spell, with
capacity reused between its pages. It can have no more entries than
the block list bound. The second buffer class holds one extra vector
per pooled buffer. It selects n <= 4096, without a claim about allocator
rounding. A column-path swap cannot donate a large column allocation
to the small class. The old budget, destination allocation, raw pages,
prefix split, worker limit and recovery remain in effect.

The logical removals are a *late* full RLE1 search and a *late* read
for CRC. Each hot page still incurs both operations plus at most four
revisited input bytes at a seam. Neither the raw representation nor
the final placement copy disappears. The direction differs from #3490
because no final destination fault moves into inversion. The edit list
is evaluated by the release placement worker. No duplicate decoded
member or externally supplied length is available to that worker.

## 16 December, execution and disposition

The [before-screen note](results/direct-before-screen.txt) recorded the
shared-VM constraint and the concurrent checks before any timing. The
initial empty-prefix test erroneously passed an empty orbit to
`repeat`, which requires non-empty input. This was found by inspection.
A real block must pass `orig_ptr < n`. The corrected test exercises the
empty parser identity and keeps every nonempty case. The corrected
isolated [seam tests](results/direct-seams.txt) passed before collection.
All conditional code used by the timed binaries remains unchanged.

The collector finished all 55 calls and [recorded the raw SHA-256](results/direct-collected.txt)
before 15:20 UTC. No new timed work is authorized by this recovery.
The [staged library record](results/verified-library.txt) covers the
corrected sources. The earlier, stale release build is accounted for
[separately](results/original-fixture.txt).

At 15:18 UTC the original-affinity suite reported
`parallel::plan_tests::the_policy_here` failed. The pre-screen rule
makes any such failure disqualifying. [The invalidation](results/direct-invalidation.txt)
records the digest before any comparison or scoring. No timing result
is inferred, no gate is relaxed and no row is replaced. The
[integrity check](check_rows.py) verifies order, routes, binary proofs,
length, fold, chronology and internal time accounting without computing
relative performance. It [passes](results/direct-integrity.txt).

The same topology check [fails on stock](results/direct-topology.txt)
without using the adapter. The VM allowed five distinct physical cores
and four quota-backed CPUs. Rust reported four available threads. The
unchanged Linux assertion compares these incompatible counts. The
control rerun under CPUs 0–3 changes the affinity of the tests only.
[Per-test outcomes](results/library-matrix.tsv) preserve all three
configurations. Neither an explanation of the failure nor a pass under
other conditions can validate the original rows.

The direct hypothesis has an executable structural result only. All
932 eligible OSF blocks returned length, absolute edits and CRC. The
late raw search examines 35,580 bytes and the placement-time CRC
reads 35,568 bytes on this input. The actual computation now runs during spelling.
The remaining contiguous write is exactly as large. CPU savings and
wall-time savings are unknown. The old lending study remains closed.

## Integration boundary

The historical fixture and the new activation check have independent
stops. The former lacks the recorded admission evidence, and the latter
fails its test condition. Nothing is ready for the workstation. Review
the exact research head of #3503 for the prior objections, all eight
sites in unsafe functions, and the direct adapter. An eligible holder
may re-acquire this investigation and integrate the research record
after independent scrutiny. This does not authorize a further run.

The corrected executable recorded 285 passed, 1 failed, 6 ignored, 0 unfinished on CPUs 0–4.
On CPUs 0–3 the same executable recorded 286 passed, 0 failed, 6 ignored, 0 unfinished.
The earlier release diagnostic recorded 184 passed, 2 failed, 5 ignored, 101 unfinished.
Its two failures were isolated in the superseded executable before
that diagnostic was stopped. The [outcome table](results/library-matrix.tsv)
distinguishes ignored tests from tests without a verdict.
