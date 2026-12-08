# PackedWord32 and inline LONG: prospective physical screen

Registered 3 December 2026 before physical data. This is one bounded §2c / C1a
architecture screen, not production acceptance. The direct-output and literal-branch
obstructions in #2434 remain immutable. No decoder library is changed here.

Question: do #2434's separable zero-extra-heap inline LONG (`V3A`) and its wider
PackedWord32 composition (`V3B`) improve paid physical i9 elapsed wall time over
both local matched controls and shipped decoding? The representation changes
construction, spelling and cache traffic, so VM instruction/CPU wins cannot settle
this. Passing identifies a minimal production-port candidate under ordinary gates.

## Exact inputs and paid contract

`physical-source-pins.json` freezes all decoder/dependency trees and input/statistical
helpers at master `afe34f05c8ab09468f70a4f1aac83824d0b38ccd`. Pins are verified as
`HEAD:path` objects and do not require ancestor history in shallow workstation clones.
The adapter, registration and executable hashes are archived. Rust 1.99.1, ordinary
release codegen (fat LTO, one codegen unit, matching root release), no RUSTFLAGS, unrestricted unpinned i9-10900K: 10 cores / 20 CPUs.
An explicit unlimited cpu_quota object is required; unavailable telemetry is unknown.

All research arms call the unchanged #2434 library and its same overlapping pool:

| arm | exact registered decoder |
|---|---|
| dense | C3_v2_dual2inl |
| packed-a, packed-b | C4_p3_packed_slab, identical A/A controls |
| long16 | V3A_p16_chunklong_s16 |
| packed32 | V3B_p32_chunklong_s16 |
| ship | current root BzReader default |

These local controls are the #2434 matched implementations, not a claim that their
source is byte-identical to historical #2391 or #2396. At budget 1 every arm decodes
sequentially. At budgets 4/8/10/12 each research pool uses budget minus two workers,
plus its scanner and calling consumer. Ship uses BzReader::parallel(budget - 3), reserving its scanner, input feeder
(`src/read.rs::BzReader::on`) and calling consumer. Record the API worker request,
actual constructed workers and total threads. The adapter refuses total > budget;
research total is workers + 2, shipped total is workers + 3, and sequential total is 1.
The default ship plan may trim workers, so totals can be below the bound. No decoding, discovery, construction or output work is precomputed.

Compressed input is loaded before the timer. Each fresh process measures decoder
construction, complete decoding, ordered output consumption and teardown; repeats
construct a new decoder every time. Research emits ordered chunks; ship reads through
a 1 MiB buffer. Timing consumes every output byte without a whole-input output Vec.
SHA-256/length parity against independent libbzip2 is checked for every cell/arm before
timing. Peak process RSS includes the loaded compressed input and all decoder state.

The existing forward_adopt input preparation supplies pinned Wikidata x4 and scale-4
text plus records/random/runs/pattern/onebyte. Primaries: 1/4/8/10/12; secondaries: 1/8.
Nine paired rounds per cell. Six-arm order rotates deterministically; two seconds settle
per round. One shared repeats count, based on the fastest warmup, targets 0.2 seconds
and caps at 64. Retain every row. The measurement limit is 900 seconds; expected whole
attempt 15–25 minutes including build and parity. Partial grids are VOID. One physical
attempt, no automatic rerun, selective rejection or sample extension.

## Frozen readback and decision

Use existing paired log-ratio Student-t 95% intervals (`bench/mtf_fold.py`). Report
long16 and packed32 separately against dense, packed-a and ship, plus packed-b/packed-a.
A/A geometric mean ratio outside [0.97,1.03] in any cell invalidates the whole attempt.

For each candidate, any primary comparison whose lower confidence limit exceeds one
is REGRESSES. TRANSFERS requires at least one primary interval wholly below one against
each of dense, packed-a and ship, and no primary regression. Otherwise INCONCLUSIVE.
These labels answer the prospective architecture question; they add no production
minimum-effect or all-count win threshold to standing §1–2. Full valid evidence of a
useful gain may be assessed separately under that policy, retaining this verdict.

List all secondary point losses above 5% and RSS growth above 10%, including absolute
baseline/candidate RSS and elapsed time; retain all comparisons, not only these costs.
A diagnostic result never waives guards, safety, correctness or independent C6 review
for adoption. Inline LONG is the smallest port if both candidates transfer; PackedWord32
is eligible separately when its additional benefit justifies its measured resources.
Do not modify or repeat another pending physical attempt.

## Scope, effort and handoff

Preparation effort cap: two hours for a safe adapter, bounded correctness/scorer tests,
one smoke and ordinary review/integration. SMOKE-NOT-EVIDENCE is never target evidence.
Local smoke may use available Rust 1.90.0; physical runs enforce 1.99.1.
The investigation owns only this research directory and no queue/recipe files. After
integration acquire an ordinary run claim for the existing recipe/queue surfaces, freeze
an exact reviewed green pin and queue once under standing authority. If blocked by a
holder, preserve the exact code pin and next action. No separate coordination system.
Read the archived bundle at its receipt's evidence commit, verify SHA-256, and execute
`python3 research/composition-probes/packed32-long-physical-screen/physical.py BUNDLE_DIR --score`
from the exact ready pin. Record all costs and the smallest production-port, repair or
defer disposition; a queued run is a handoff, not completion.

Before physical data: source pins include #2448 complete-throttling telemetry repair.
The earlier Rust-1.90 smoke and its exact registration/scorer snapshots remain under
`smoke/20261203T115021Z`; they are not physical measurements. The A/A quantity is
explicitly named geometric mean ratio, matching the unchanged statistical helper.

Pre-data resource correction: direct inspection found BzReader's separate input feeder
in addition to its scanner and consumer. The first smoke exercised byte correctness,
but its inherited ship API parameter did not bound total threads and its timings have
no comparative interpretation. Preserve it unchanged; the corrected adapter and a
second wiring smoke validate the explicit resource ledger above before queueing.

Pre-data build correction: the standalone adapter explicitly matches root release
fat LTO, rather than inheriting the research crate's no-LTO default. All six arms
share this profile in one executable. The root dependency enables `moonshot` to
expose the unchanged research APIs; ship still invokes the default BzReader route.
Earlier no-LTO smokes remain wiring evidence only; final build validation uses fat LTO.
