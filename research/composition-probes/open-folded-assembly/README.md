# Completed-donor folded assembly

Investigation: `decoder-composition--open-folded-assembly`.
Base: `cdc749ef67a1012a96ac6f17d8c664941780c7fd`.

## Frozen question and decision rule — 10 December 2026, before data

Compare the round-68 aged two-direction policy with no copies, using the same
16 rank anchors, four-lane logical schedule, input blocks, M2 slice assembler,
and one cold 1024-set, four-way, 64-byte LRU per block. Retain cache state from
walk to assembly. Donors contain completed ordinary bytes only. No destination
hole, reserved skipped storage, materialised repair, or separate fix-up pass.
Use the existing M2 `SliceRleCrcAssembler` unchanged for byte/error/CRC checks;
feed donor storage through its existing state, including later-text donors,
slab crossings, four-byte RLE1 runs across descriptors and 32 KiB CRC boundaries.

Before pricing corpus arms, pass deterministic descriptor/storage boundary
checks. Then price the 12 pinned Wikidata windows, all 233 complete Open blocks.
Keep the original lane policy and age clock (ordinary edge reads plus dispatches)
fixed; do not tune thresholds or select blocks. Charge edge and dictionary
reads, lane-slab stores, flush reads/stores, tail copies, ordinary and donor
assembly reads, final output stores and CRC reads, cut/probe flags, table probes
and publications, descriptors, slab-location mapping and metadata initialisation.
Report each charge separately. The 0.95M-fill estimate is a hypothesis.

The baseline is M2's linked full chunks and tails, not shipped stitched Open.
Candidate uses packed ordinary bytes per segment and a literal/copy piece list;
copy descriptors consume logical output but no packed storage. A segment's
ordinary packed coordinate plus a slab-location vector maps to append-order
chunks/tails. All donor storage survives through assembly, including off-cycle
storage in synthetic tests. Corpus tests are valid single cycles only.

`STOP` if fully charged folded fills are at least baseline. `UNSEPARATED` if
correctness or cost/schedule uncertainty prevents a supported sign. Only a
positive fully charged margin justifies an i9 handoff; no production change,
no queue work, and T113 remains parked. Hardware latency is not inferred from
line fills. Budget: 90 minutes active work, at most three model repairs and one
full 233-block comparison after exactness (plus deterministic replay); no i9.

## Prior evidence and limits

Round 68 proposes redirecting M2's assembly instead of fixing holes. #2997
(`877f87efd7f718e18c59bea95bfdae45eb333f02`) proves a separate synthetic
segment-relative storage adapter, not this M2 representation or timing. #3002
(`5a7c20e08291`) distinguishes source edge issue from emission/publication: a
publication cannot prevent already-issued loads. This model retains the declared
round-68 logical schedule, charges every jump's dispatch edge, and attributes
only future interior demands to skipping. It does not assert the schedule is the
compiled shipped walk. All four lanes share one worker cache. Construction
warmth, prefetch, overlap and other workers are unmeasured; cold LRU is a model.
The per-rank certificate table is charged explicitly, not treated as free.

M2 inspection: `flush_full_chunk` copies the reusable lane slab into `bwt_out`;
tails are copied to `arena.tails`. M2 retains the resulting chunk/tail storage,
not every original lane slab. Its assembler traverses chunk links in cycle order.
