# Direct equal-width replacement: pinned validation

Frozen 2026-12-10 before new measurements. Claim: `endpoint-direct-tie`.
Baseline: `265fda0fa1b6011afbb741360404b22ff3601e32`.
Candidate: apply that commit's
`docs/journal/2026-12-08-routing-and-spelling/endpoint_tie_replace/direct_tie_replacement.patch`
verbatim. This is T95 arm 0; no new elimination design is proposed.

## Contract and decision

The claim freezes a 90-minute local budget, no more than two profiling passes per
arm, exact retained-arrow/word and decoded-byte/CRC checks, and conditional paired
i9 execution. Native builds use Rust 1.99.1 with the root release profile. Miri
uses nightly, as the repository's Miri workflow requires; it is not available on
stable 1.99.1. Native VM elapsed times are diagnostics, never target-machine
qualification. Preserve raw failures as well as passes.

Run the existing `open::checks`, `open::b5`, endpoint/spiral tests, guard corpus
and malformed-input tests. Compare all 431 whole blocks from the twelve pinned
Wikidata windows under OpenCells and ForcedOpenCells to the independent Plain
decoder, checking every byte and the returned block CRC. Inspect generated code
and Callgrind source attribution for the actual root constructor. Count
elimination separately from setup, bottom assignment, dictionary materialization
and band/wiring work; the historical induced_with total is not an elimination
timer. Instruction/load/store counts are not elapsed-time savings.

## Source-level adversarial review of the preserved patch

Reviewer involvement: this contribution imports the existing journal patch; its
reviewer did not design or implement that patch. The production endpoint module
and the patch contain no unsafe Rust. The existing downstream unsafe consumers
retain their contracts, hence the arrow audit, mutation, differential, fuzz and
Miri checks remain relevant. No new safety exemption is asserted.

For proper ties the word is still computed by `join(word(x), word(y))` before
any list write, and assigned to x. Widths remain unchanged. The source tail x
has next=0. If its predecessor is y, the source suffix u,y,x becomes u,x by
changing only u.next and x.prev; x.next and sentinel.prev already name the final
state. Otherwise pop_tail(x,0) first updates the source list, then y's current
predecessor and successor are read. Replacing y with x preserves both reciprocal
links even when y's successor is the old predecessor of x. The source sentinel
is included normally when y was first. Finally pop_tail(y,1) removes the image
tail, leaving x's image position unchanged. Dead y links are never traversed.

The strict branches retain the same operands, join and width subtraction.
Common-tail removal remains before the join and comparison, so x=y cannot enter
the replacement path. The remaining-row debit, positive-width assertion, arena
room check, growth boundary and SPIRALS branches are unchanged. No replacement
adds a node or rule, changes handle numbering or modifies the retained-row stop.
The test evidence below will check this argument against the implementation.

## Evidence log

Pending. Frozen journal measurements on Rust 1.97 are prior evidence, not results
of this validation. Queue mutation is currently reserved by
`workstation-duration-pressure`; no queue edit is covered by this hold.

### Elapsed diagnostic frozen after the count verdict

The two Callgrind pairs reproduce a lower-work **STOP** under Rust 1.99.1;
that verdict is not reopened. The owner additionally requires the actual
constructor's elapsed split, which counts alone do not supply. `time_phases.py`
freezes that independent diagnostic before its data: exact baseline/candidate
source snapshots, boundary clocks only, the same 431 real blocks through
`decode_block<OpenCells>`, one discarded matched warmup and twelve alternating
paired one-pass rounds (233 actual Open constructors per pass). Native Rust
1.99.1, original release settings. The clocks report setup, elimination including
arena growth, bottom-coordinate assignment, dictionary plus band materialization,
and subsequent retained-edge wiring separately. No per-step timer, new algorithm
or production instrumentation. Dictionary time includes its surrounding band
extraction; it is not a pure `Dictionary::code` timer. Wall intervals are summed
single-thread host elapsed intervals, not i9 core-ms or a shipped parallel result.
The diagnostic consumes at most ten additional local minutes within the existing
90-minute scope; report paired mean differences and geometric ratios with 95%
Student-t intervals, without a new acceptance verdict or i9 trigger.
