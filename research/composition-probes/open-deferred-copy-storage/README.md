# Completed-source copies through Open's output storage

Investigation: `decoder-composition--open-deferred-copy-storage`.
Source base: `440cdb3a117fd8fdf58b818e7600d21b1c4eca32`.

## Frozen scope, 10 December 2026

T113/T115 count retained visits and certificates. This independent prerequisite
asks how a completed ordinary source survives the real `src/open/lanes.rs`
storage lifecycle. No change to production, no physical timing, no cache claim,
and no change to the held T115 census. Review the 11:56 census and 12:21 reuse
note at `4bdc83fcd77be130e06ac7697fcd1c28f59d10ee` as inputs.

Develop a reference storage adapter using segment-relative byte coordinates,
not pointers into recycled slabs or append-order output. Feed only audited,
completed ordinary-source copy jobs, reserve every skipped byte, preserve every
segment until its source obligations are discharged, then order output, fix
copies, discard off-cycle segments and perform periodic repetition. Test source
and destination slab boundaries, tail-only segments, lane refill, source storage
relocation, arbitrary job order, same/cross-segment jobs and periodic off-cycle
sources. The model may use synthetic segment tapes; this does not establish
availability of certificates in an actual retained graph.

Decision rule: an exact model and proof of relocation invariants, or a minimal
counterexample and scoped obstruction. Report mapping, reservation, publication
and fix-up obligations separately. No timing or production acceptance follows.
Budget: 90 minutes active work, at most 10,000 deterministic small scenarios and
100 large-slab scenarios; no workstation. A model mismatch must be fixed or
reported, never excluded after seeing it. Keep the original test parameters.

## Result: exact storage adapter, not a decoder implementation

`model.py` implements append-order slab flushing, in-place chunk permutation,
backward tail insertion and completed-source fix-up. Run:

```sh
python3 research/composition-probes/open-deferred-copy-storage/model.py
```

The fixed seed suite checks 2,000 small scenarios and 32 with the real 4,096-byte
slab size, each in forward, reverse and shuffled job order. All 62,847 jobs pass:
58,909 cross-segment and 3,938 same-segment; 17,653 source and 19,354 destination
spans cross a slab boundary. There are 9,258 jobs from an off-cycle source to a
marked-cycle destination. These are generated storage stress counts, **not a
Wikidata census, retained-graph certificate count or speed result**. `results.json`
records the executable SHA-256 and replay outcome.

### What the production source requires

At the base pin, `Walk::flush_full_chunk` copies a lane slab into append-order
`out` and immediately reuses the slab. `Walk::hit` copies each final tail into
`arena.tails`. `walk` permutes full chunks by segment cycle order, truncates
`out` to on-cycle chunks, inserts on-cycle tails backwards and calls `repeat`.
A publication containing a physical slab pointer or an append-order output offset
is therefore not a stable source location.

Represent a job as `(dst_segment, dst_offset, src_segment, src_offset, len)`.
Offsets count **all logical bytes**, including skipped holes. Track each segment's
length and reserve those holes through the same slab/chunk/tail layout. A skipped
span cannot simply advance a retained cursor: omitting its byte positions breaks
all later segment offsets, chunk counts and final length.

After all lanes finish, compute segment bases from their lengths and the actual
segment-cycle order. Reorder all segments, including off-cycle ones, and insert
all tails; then resolve each job to `base[segment] + offset`. Apply copies before
truncating off-cycle material and **before** `repeat(n, out)`. If jobs are proved
never to use off-cycle sources, the original truncation remains valid instead;
that is an additional certificate restriction, not a consequence of completion.
The tiny off-cycle witness in the model shows the storage failure but does not
claim the current unrefined certificate algorithm admits that particular graph.

The ordinary-source restriction is decisive: every source byte was ordinarily
written before publication, no source includes any skipped hole, and destination
intervals are disjoint because each segment advances monotonically. Thus the
union of source intervals is disjoint from the union of destination intervals.
Layout permutation preserves that fact, so no fix-up changes a later source and
all job orders produce identical bytes. This proof does **not** cover the newer
early-donor/paired-jump scheme, where sources may contain holes and reverse-order
repair has separate conditions.

### Cost and storage obligations for T113

| Operation | Separate quantity to charge |
|---|---|
| Cut/probe discovery | wiring comparisons, cut/probe bitmap bytes, construction time |
| Hot probes | count and time even when no certificate succeeds; bit test versus table access |
| Publication | emitted records, invalidations, table size/initialisation, and source/segment metadata |
| Jump reservation | skipped logical bytes, slab boundaries crossed, chunk/tail handling and any zero fill |
| Mapping | segment-length updates, cycle tracing, prefix bases, per-job coordinate translation |
| Fix-up | jobs and copied bytes, donor reads and destination writes, separate core-ms |
| Output settlement | chunk permutation and tail insertion including retained off-cycle sources |
| Bounds/fallback | skipped **and** walked retained visits, total logical bytes, abort/discard of every job before ordinary fallback |

A straightforward packed job uses five `u32` fields (20 bytes, if verified by the
implementation); two arrays of 16 `u32` lengths/bases need 128 bytes. The existing
four slabs and 16-tail bound can remain unchanged. On valid disjoint retained
segments, total emitted ordinary plus skipped bytes across all segments is at
most `n`; preserving off-cycle segments until repair does not require a second
full-block buffer, but can increase bytes moved during tail settlement. Charge
the actual Vec capacities and table allocation, not only these field sums.
The Python model intentionally retains per-byte ordinary masks for validation;
these masks and its Python allocations are not a proposed decoder representation.

Even when reserved holes need no explicit clearing (the reusable slabs already
contain initialized bytes), current full-slab flush and settlement still copy
those positions. Fix-up writes the copied bytes again. Therefore logical output
copies do not automatically save output traffic; the saved work is primarily
word lookup/expansion and edge traversal, with an added source read. The bounded
storage adapter settles exactness and relocation, not the sign of that tradeoff.

### Reproducible handoff

Compose this adapter only after T115 identifies eligible costly visits or T113
provides matched i9 evidence. Start with completed ordinary sources, keep the
production error/fallback path unchanged, and audit every source, destination,
landing and byte in a branch-only prototype. Check real single-cycle, periodic
multi-cycle and malformed corpora; this synthetic model does not certify those
Rust paths. Price probes, publication, reservation/mapping, settlement and fix-up
separately in the matched build, followed by total Open and decoder time at the
same input, worker count and destination physical-core placement. A donor touched
on another physical core provides no private-L2 warming evidence. No production
patch or physical run was made by this investigation.

## Independent integration review, 10 December 2026

Reviewed PR #2997 at `877f87efd7f718e18c59bea95bfdae45eb333f02` against
journal master `6a77f0a84d2e9cb93c20c315baa6df849e63e77d`. Replaying the
unchanged `model.py` reproduced `results.json` byte for byte, including its source
hash and all 62,847 jobs. The relevant production `src/open/lanes.rs` is unchanged
between the source base above and that journal pin. Reading its full-chunk cycle
permutation, truncation, backward tail insertion and repeat confirms the adapter's
stated relocation obligations. The source-hole exclusion and monotone destination
append make the order-independence argument valid under the stated contract.

The original suite uses period-seven tapes. A separate adversarial replay,
`python3 research/composition-probes/open-deferred-copy-storage/review.py`, uses
distinct integer labels for ordinary writes, with an independently appended oracle
for each segment, random segment order and forward/reverse/shuffled repair. It
passes 256 cases and 26,867 jobs, three orders each. Labels are abstract byte
positions: this deliberately tests storage transport, not BWT eligibility or a
byte-alphabet certificate finder. These additional cases do not replace or alter
the original frozen suite. No production Rust path was changed or certified.

**Superseding next dependency.** The earlier T113 handoff above is historical.
[Round 70](../../../docs/journal/2026-12-08-exchange/round-map.md) and its
[13:39 instruction ledger](../../../docs/journal/2026-12-08-exchange/2026-12-10-inband-cost-chatgpt.md)
stop walk-time observation before hardware: in the better independent C++ build,
live decision work costs 24.528 instructions per surviving dispatch against only
1.457 left by advance-supplied jumps after scalar assembly. These are instruction
counts with a particular assembler, not i9 elapsed time or a universal lower
bound. The journal's separate Callgrind control supports the bookkeeping concern;
this integration review did not rerun those instruction experiments.

The storage result remains **EXACT-STORAGE-MODEL-ONLY**. Modeled cache-fill savings
are not physical speedups, and donor completion is not a private-L2 residency
certificate. This review authorises neither a dense publication table revival nor
an i9 run. A copy line now needs a materially different, cheaply acquired static
catalogue before paid composition; T116's no-copy lane-count/refill/overlap question
is the journal's main edge-read dependency. Neither is implemented here. Off-cycle
donor lifetime, malformed-input guards, fallback restoration, actual capacities
and the full construction-to-consumption cost remain obligations of any future
Rust port, even if it uses compact in-band tags.

### Final journal refresh: 14:10 static catalogue and lane-width screen

Master `f5a6a26855acb0006303d4200a27974bb1fdd95b` adds
[static gap induction and lane widths](../../../docs/journal/2026-12-08-exchange/2026-12-10-gap-catalogue-chatgpt.md).
The static catalogue existence question is now answered: the wired queues support
exact lengths, spans and landings, but this implementation's join loop alone
costs 224.90M instructions (preparation excluded), so T113 stays stopped. This
supersedes the existence uncertainty in the preceding review, without changing
its storage verdict. It does not establish a general impossibility result.
The journal's next concrete comparison is plain Rust M2 at four versus eight
lanes, retaining unrolled sixteen as a sensitivity control. Its modeled service
rounds and C++ instruction counts are distinct from physical timing. This review
reads that result; it neither reproduces that experiment nor takes its work.
