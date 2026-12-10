# Independent integration review, 10 December 2026

Reviewed PR #3001 at `833c03ba835ee8cec167d55d2c4134bbab7dad09`.
Current journal read at `f5a6a26855acb0006303d4200a27974bb1fdd95b`.

**Verdict:** accept the source-control and cache-model evidence in its declared
scope. The historical physical handoff is superseded. The evidence does not
admit a new T113 implementation or i9 run.

## Three different claims

- **Storage and byte correctness:** the primitive-cycle oracle checks donor
  availability, every skipped rank, segment boundaries, byte equality and the
  successor landing. Both deferred repair orders produce the original encoded
  bytes. These checks are before RLE1 expansion; they neither validate production
  malformed inputs nor establish the physical slab representation. The separate
  storage work in #2997 and folded M2 work in #3003 have their own contracts.
- **Cache models:** four cursors share one modeled private cache. All retained
  references, including startup/tag/refill touches, update the cache. The
  hypothetical metadata prepass selects jumps before batch reads; completion
  cannot erase an issued read. The 4096-line fully associative stack and 1024x4
  LRU mapping charge edge references only. The counterfactual per-rank issue
  queries do not warm the cache. Selected baseline misses and net avoided misses
  remain distinct: 604,359 selected emitting misses yield 585,265 fewer total
  misses, with a 19,094 retained/control externality.
- **Physical measurements:** no elapsed-time or i9 result is established here.
  Source-level read order is not optimized machine issue order, and model
  alignment is not a recovered physical mapping. Oracle graph/flags/coordinates,
  metadata traffic, dictionary loads, slab work, assembly and CRC remain unpaid.

## Superseding journal evidence

The [13:39 instruction screen](../../../docs/journal/2026-12-08-exchange/2026-12-10-inband-cost-chatgpt.md)
prices a different in-band realization. Its better live arm adds 41.48% walk
instructions and 14.04% through scalar assembly even with cut preparation and
restoration free. The advance-supplied control leaves 1.457 instructions per
live dispatch after assembly, against 24.528 for live decision work. These are
container instruction counts, not hardware latency measurements and not a
reproduction of this one-way cache policy.

The [13:55 independent check](../../../docs/journal/2026-12-08-exchange/2026-12-10-ir-floor-claude.md)
corroborates expensive observation with a separate Callgrind control. T113's
walk-time observation line is STOP before hardware. This supersedes the earlier
“parked pending matched i9 costs” wording retained in this investigation's
original result; its positive cache opportunity cannot restart that line.

The [14:10 gap catalogue](../../../docs/journal/2026-12-08-exchange/2026-12-10-gap-catalogue-chatgpt.md)
then constructs exact static geometry, but its inner contraction loop alone
costs 224,896,259 instructions. That implementation also leaves T113 stopped.
It is a priced implementation result, not an impossibility theorem for every
static catalogue. The current independent dependency is plain Rust M2 at four
and eight lanes, with unrolled sixteen as a sensitivity control, separating
refills from overlap. This review does not take or duplicate that work.

## Reproduction

The original 24-file SHA-256 manifest passed before any review edits. GCC 14.2
and Python 3.12.14 reran the unchanged exact-head code with assertions enabled:

```sh
bash research/synthesis/open-lockstep-line-reuse/reproduce.sh WINDOWS_DIR OUTPUT_DIR
python3 research/synthesis/open-lockstep-line-reuse/trace_check.py
```

All twelve input SHA-256 values matched `bench/wikidata.json`. The bounded
small tests passed 100,000 stack queries, 100,000 four-way queries, 778,560
logical policy cases with 96,856 jobs and 778,560 source-control cases with
97,000 jobs. The independent pinned interpreter matched all 128 fixtures:
83,964 reads including tags and 64,544 emissions.

The aligned, offset-60 and source-control corpus runs each produced 699 policy
rows (233 blocks times three policies). Every original CSV column reproduced,
normalizing only input-path prefixes; the original summary keys also reproduced.
The source-control summary and event receipt matched exactly. Additional zero
control fields in the old logical schedule are expected from the final code's
expanded schema. The machine-readable comparison is `data/review-20261210.json`.

The original result CSVs, frozen rules, amendments and verdicts are retained.
Only the current-status note, this review and its receipt were added. Production
code, replay code, queue entries and the dense-table realization are unchanged.
