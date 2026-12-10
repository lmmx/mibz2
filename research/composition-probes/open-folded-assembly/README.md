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

## Implementation checkpoint (before the full comparison)

The first window passed 44 arm-block byte/CRC checks. The 45 deterministic
synthetic cases and M2's two existing tests pass. The first compile inspection
corrected long-word slab writes to interleave each flush; before the full run,
flag construction was expanded to its actual adjacency/successor reads and
assembly coalesces physically adjacent chunks as M2 does. Pilot CSV is retained;
its cost ledger is superseded by these pre-full-run corrections. No threshold,
input selection, or decision rule changed.

The priced realization deliberately matches the original per-rank publication
arrays: two 32-byte Offer slots per retained rank, explicitly initialized per
block. It is not a compressed-table implementation. Four flag bits and an
anchor bit share one byte/rank. Slot contents include a completed ordinary
packed offset in addition to logical coordinates. A descriptor is four u32s
(source segment, packed offset, length, kind); literals and copies share the
piece list. Only literal pieces are extended by ordinary writes. Chunk mapping
is one u32 per retained full slab. M2's u16 links and 16-byte segment header are
charged in both arms; candidate also pays its lookup vector and piece updates.

Addresses are disjoint 4 GiB regions aligned to the same cache set. No host
allocation addresses or elapsed-time claims. Reusable lane slabs are 4 KiB,
with 16-byte stores for inline words as in M2; full flushes read the lane slab
and write append-order storage. Tails are copied and all storage is retained.
Output stores and 32 KiB CRC reads are priced after each consumed slice. The
scalar output-size counter has the same RLE1 expansion but does not reproduce
M2's <=4-byte output carry timing; that residual cannot justify a positive
handoff. A decisive loss can instead be certified if publication-table
initialization alone exceeds the complete baseline fills. Allocation growth,
compiler spills, allocator headers and writebacks are not fill credits.

The Rust harness compiles M2's source by path, unchanged. It checks independent
contiguous RLE1/CRC against directly supplied physical slices for both scalar
and detected SIMD kernels. Audit-only concatenation checks raw bytes; it is
never supplied to the descriptor assembler. Corpus transport is temporary and
regenerable; original input hashes and code hashes will be retained.

### Third model correction: M2 scans before consumption

The first full result is retained as `blocks-v1-single-read.csv` and
`totals-v1-single-read.json`: STOP, 23,224,309 baseline versus 71,384,681 folded
fills. Source review found that M2's `has_quad` scans a slice before copying or
expanding it. The final model charges a full additional input scan before every
consumption, separately for ordinary and donor slices. This deliberately
charges the complete scan even when a run makes `has_quad` stop early. It is a
conservative source-level envelope, not a compiled access trace. The correction
preserves all policies, allocation layouts and the original STOP verdict; final
results below use it. No further model variants are admitted in this take.

## Result: STOP for the dense-table realization

On all 233 pinned blocks (209,697,662 encoded bytes), both arms match the
original block bytes and CRC with the unchanged M2 assembler, in scalar and
detected-kernel modes: 466 arm-blocks. Forty-five synthetic boundary/error
cases and M2's two original tests pass. The policy exactly reproduces round 68:
1,266,719 publications, 1,773,502 probes, 360,728 descriptors and 35,385,272
copied bytes. There are 136,102 later-text donor jobs and 7,702 donor spans
crossing a 4 KiB slab boundary.

| Fully charged model | M2 baseline | Folded aged ±1 |
|---|---:|---:|
| Total 64-byte fills | 23,224,949 | 71,384,681 |
| Edge reads | 11,485,521 | 12,476,657 |
| Dictionary reads | 1,335,113 | 1,910,352 |
| Initialisation and flag construction | 932 | 36,223,302 |
| Probe / publication | 0 | 2,145,383 |
| Descriptor writes / reads | 0 | 2,279,083 |
| Ordinary and donor consumption plus scan | 3,276,958 | 3,145,210 |

The detailed CSV includes every category's line touches and fills, including
slab and tail traffic, mapping, flags, output and CRC. Folded costs
48,159,732 additional fills. More decisively, initializing
the two 32-byte per-rank tables alone requires 26,567,581 distinct cold fills,
which exceeds the complete modeled baseline by 3,342,632. This
scoped rejection does not depend on granting the candidate a zero-cost map or
on declaring a publication to prevent an already-issued edge load.

Slab/list storage peaks at 917,070 bytes baseline and
941,308 folded; including the candidate's dense table, flags
and lane observation state raises its peak to
15,955,219 bytes. These are explicit layout
bytes, excluding common graph/dictionary/final output and allocator overhead.

No i9 handoff: there is no surviving margin. T113 stays parked. This rejects
the tested dense per-rank realization, **not every folded assembler**. A
compressed publication structure would be a changed mechanism requiring its
own exact lookup/construction costs; deleting the initialization row after
seeing the result is not that implementation. The declared cache model also
does not establish compiled M2 miss counts or latency.

## Reproduce

Use the 12 windows from bench-data pin
`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, extracted without modifications.
`run.py` checks every SHA-256 in `bench/wikidata.json`. From the repository root:

```sh
python3 research/composition-probes/open-folded-assembly/run.py --windows /path/to/windows
```

The recorded toolchains are GCC 14.2.0 and Rust 1.90.0 (the installed runtime;
repository pin 1.99.1 was unavailable). This is correctness and abstract cache
accounting, not a compiler-performance comparison. Put cargo/rustc on PATH;
`RUSTUP_TOOLCHAIN` may select an already installed compiler and auto-install
is disabled. `--summarise` rechecks totals and policy counts without rerunning.
`data/manifest.json` pins inputs, model, inherited assembler and tool versions.
All new Rust is safe; no production source or root build file changed.

## Reconciliation with the moving journal (integration checkpoint)

`cdc749ef67` was committed at 13:09 during this clone's creation and already
contained the 13:06 `2026-12-10-fold-placement-chatgpt.md` result. I read that
entry only at this final checkpoint, after the round-68 implementation. Its
indexed 16-byte offer representation already lost (+39.7% aged), even while
its directory construction/clearing was free. This investigation's cost result
is therefore confirmation with a different, explicitly dense and initialized
representation, not a new discovery that directories can lose. Its reusable
increment is executing the **unchanged Rust M2 assembler** on both physical
slice streams, which the 13:06 journal could not do because Rust was unavailable,
and making the dense-table initialization obstruction explicit.

Subsequent commits `37917c7112` (13:15) and `adb22ddbaa` (13:24) introduce and
check a materially different **in-band** publication representation. The
13:11 journal reports a 7.46% aged model gain with cut bits supplied at wiring;
the 13:22 checker audits packed offers, collisions, overwrites and issue-time
forwarding. Those are their reported model results, not rerun or adopted here.
They do not use these losing per-rank arrays, and this STOP does not apply to
them. Their instruction gate and construction/forwarding/restoration charges
remain separate. No replacement implementation, i9 run or T113 status change
is made by this contribution.

### Independent integration checkpoint

The [independent review](REVIEW.md) reproduces the full result at the submitted
head with Rust 1.99.1 and preserves the original logs. It also reads the later
13:39/13:55 instruction STOP and 14:10 static-catalogue result: the catalogue
exists but its measured construction remains too costly. T113 stays stopped;
the next journal comparison is plain Rust M2 lane width, not a dense-table or
compact-tag revival. These later results do not change this frozen verdict.
