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

## Result: STOP for the pinned lower-work screen

The preserved patch is correct in the checks below, but its Rust 1.97 instruction/store saving does not survive the pinned Rust 1.99.1 build. The two independent executable builds agree on the sign. No i9 run was registered, queued or signalled. This is a scoped lower-work STOP, **not a measured native slowdown or a claim that direct replacement cannot be useful under another compiler**. The older 1.97 result remains unchanged. No rescue was attempted.

### Actual induced constructor: generated counts

Valgrind 3.24.0, `--tool=callgrind --cache-sim=yes --collect-atstart=no --toggle-collect='*induced_with*'`, one pass of the actual root `decode_block<OpenCells>` over the 12 SHA-256-checked real windows. There are 431 blocks and 233 actual Open constructors; tiny tails take the unchanged fallback. The second pair uses identical final drivers and full debug information; release optimization, fat LTO and one codegen unit are unchanged.

| Counter | Baseline | Candidate | Change |
|---|---:|---:|---:|
| Instructions (Ir) | 667,564,371 | 683,452,957 | +2.380% |
| Loads (Dr) | 123,817,607 | 121,451,297 | -1.911% |
| Stores (Dw) | 85,216,562 | 86,316,112 | +1.290% |

The first, ordinary line-table build gives Ir 667,565,821 → 683,452,776; Dr 123,817,515 → 121,451,205; Dw 85,217,474 → 86,316,092. D1 miss totals remain approximately 5.33M. Cache misses are simulated under the recorded host geometry, not i9 hardware counters. The brk-segment warning in Valgrind is retained; every run completed successfully and checked the expected block CRC fold.

Source-attributed **link-setter stores do fall**, 25,050,583 → 22,528,608 (−2,521,975). `join`-attributed stores fall 7,845,406 → 4,549,914. But shared `short_payload` source stores rise 696,960 → 1,376,155, and code attributed to line zero rises 13,525,456 → 19,217,988 stores. The latter is unattributed generated code; the data do not establish that all of it is spilling. Dictionary-specific `inline_word`, `append`, `Dictionary::code` and `spelling_hash` self costs are identical. Shared helpers, standard-library lines and line-zero instructions cannot be cleanly assigned to elimination or dictionary from these profiles. Complete raw profiles and disassembly are retained. These are executed machine memory-operation counts, not logical link-setter counts or elapsed times.

### Actual route: elapsed phase diagnostic

Twelve interleaved paired one-pass rounds after one matched warmup, from exact source snapshots with boundary clocks only. All 26 passes complete 233 Open constructors and 233 wiring calls and return CRC fold `ea01be46014b9a05`. Values below are summed **single-thread shared-cloud-host elapsed milliseconds per x1**; they are neither i9 core-ms nor parallel timings. Instrumentation can perturb register allocation and inlining. Dictionary includes band extraction and cache setup; wiring is the separate subsequent root `finish` stage.

| Phase | Baseline mean ms | Candidate mean ms | Paired ratio [95% CI] |
|---|---:|---:|---:|
| Endpoint setup | 15.372 | 16.230 | 1.0388 [0.9211, 1.1715] |
| Elimination + arena growth | 51.755 | 55.726 | 1.0511 [0.9312, 1.1864] |
| Bottom assignment | 1.528 | 1.927 | 1.1975 [0.9843, 1.4568] |
| Dictionary + bands | 35.704 | 38.899 | 1.0597 [0.9257, 1.2132] |
| Retained-edge wiring | 21.241 | 21.694 | 1.0072 [0.9027, 1.1236] |
| Whole induced_with | 104.358 | 112.781 | 1.0549 [0.9333, 1.1924] |
| Induced constructor + wiring | 125.598 | 134.475 | 1.0469 [0.9303, 1.1780] |

Every elapsed interval includes parity; **no phase-time gain or loss is resolved on this host**. The frozen lower-work STOP remains unchanged. `summary.json` also records paired difference intervals and whole decode times. No outlier was removed, and no unchanged timing rerun was performed.

### Correctness and safety

- All 431 real blocks / 209,700,196 decoded bytes match independent `Plain` byte-for-byte under both OpenCells and ForcedOpenCells, with matching block CRCs. FNV1a of the exact output is `7e03818a3b10adaa`; CRC fold is `ea01be46014b9a05`. All twelve input-window SHA-256 values match `bench/wikidata.json`.
- All retained links and words match the independent LF-arrow reference on 431 real columns / 209,706,557 BWT rows, for Narrow and forced Wide with tight arena growth. The 26,135 exhaustive column/mark/threshold triples each pass six arrow audits.
- The existing Open suite passes 52 tests (one pre-existing ignored scratch search), including full-block Wide, spirals, reuse, stress streams and the live/dead-region mutation controls. The guard-corpus suite passes 2 tests; malformed/CRC/truncation decoding passes 14 tests.
- Miri on nightly 1.102.0-nightly (2026-12-08) passes `open::b5::miri_open_kernel_small_columns` (62.81 s). Stable 1.99.1 is used for native validation and counts; the repository Miri workflow requires nightly.
- Mutation fuzzing with overflow/debug assertions (`cargo run --locked --profile fuzz --example fuzz -- 20 20261210 ... classic`) completes 32,752 cases, zero failures, against libbzip2 and the suite’s forced and shipped Open candidates. The one explicitly counted randomised-block refusal is the existing supported-format distinction, not a mismatch.
- The patch contains no unsafe Rust and changes no unsafe block. The source-level adversarial review above is independent of the journal patch’s implementation; it does not certify a new unsafe design. The removed, now-unused `cut` helper is the sole cleanup beyond applying the preserved patch verbatim.

### Disposition and reproduction

The candidate source remains at `e347d8d4238e04210591acbfff691d804696d365` on `preserve/endpoint-direct-tie-candidate`. The final evidence contribution restores `src/open/endpoint.rs` byte-for-byte to baseline; it retains the reproducible real-column audit, driver and evidence. No default optimization ships.

`time_phases.py build-base`, `build-candidate`, then `run` reproduce the frozen elapsed diagnostic in fresh target directories. `summarize.py` reproduces source-attributed count totals and paired intervals from the retained raw files. The full-debug comparison snapshots use the baseline/candidate pins, identical `examples/endpoint_direct_tie.rs`, the root release profile plus `CARGO_PROFILE_RELEASE_DEBUG=2`, and the Callgrind command above with `--read-inline-info=yes`. Counts parsed by `parse_callgrind.py` must sum exactly to each raw profile’s program totals.

Operational setup report: `swarm/incidents:2026-12-10T003100Z-4f28a1.md` (missing system profiling tools, resolved using a local package extraction). The queue file was held by `workstation-duration-pressure`; that hold was never preempted. The lower-work STOP independently removes the conditional i9 action.
