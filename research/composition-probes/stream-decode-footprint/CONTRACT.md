# Which storage can a refusal still observe?

This is scoped to the shipped default x86-64 narrow rank route on
0.5.42. See [the storage effects](../../../docs/journal/2026-12-29-storage-effects/README.md),
[the tour observations](../../../docs/journal/2026-12-29-tour-observations/README.md)
and [the page-tail proposal](../../../docs/journal/2026-12-29-tour-page-tail/README.md).
The latter saves at most one metadata lookup per page. The question here
is whether a **whole late movement** of codes is required while retaining
a valid recovery source.

The release `src/lib.rs::decode_owned` can go back to compact symbols
on early rank refusal. In `src/open.rs::run_ranks`, after `take(n)`,
the caller expects that destination back. The narrow wire leaves a
permutation and sealed spelling dictionary. The chase saves 96 heads,
plants sentinel self-links and restores **all** heads before it tests
the returned cycle. Stock puts the code tape at the back of output.
When output threatens unread tape, it moves the unread codes into the
link arena. The resulting destruction is what requires surviving queues
and strips for `RetryFromRuns`. The old links cannot be passed to a
plain walk after that store. The ordinary CRC/error check remains in
the caller for every schedule.

| Point | Live inputs | Q | Overlay |
|---|---|---|---|
| Before induction | ranks, strips, compact symbols | Stock | Stock narrow construction, smaller reservation |
| Wire | queues, sealed bands, cursors, dictionary | Write ordinary links | Write links into checked destination prefix |
| Chase | links, anchors, dictionary | Write pages over used queue space | Write pages over dead induction arena |
| Failed chase | restored permutation | Plain walk directly | Copy links back, then plain walk |
| Spelling | live page fragments, dictionary, RLE state, recovery source | Intact links remain | Ranks, bands and cursors remain |
| Failed spelling or final settlement | recovery source and destination | Plain walk directly | Rewire once, then plain walk |
| Commit | exact byte count and finalized CRC | Release ownership normally | Release ownership normally |

## Bounds and refusal points

Let `p = floor(m/256) + 98`, `end = 512p`, and `s` be the number of
thick strips. Each of the 96 paths wastes at most one partial page.
Check the original `m`, root, bit width, dictionary and sentinel
constraints. The original page builder still bounds every allocation,
validates followers, forbids empty paths and checks a full cycle of
exactly `m` codes. The tail's `used` count determines how many **live**
two-byte codes to pass to `spell_program_page`. No padding, planted
sentinel, uninitialized capacity or partial code can be consumed. The
wire and sealing invariants still supply the code range, unedited
literals, short widths 1–16 and valid LONG spans required by that
existing safe entry. A spare 16 writable bytes covers each final short
store, independent of the number of semantic bytes it emits.

- [Q](retired.rs) requires `end <= n` and `end <= used`, where `used`
  ends at the last occupied 2,048-byte chunk. Insufficient space leaves
  the queues pristine for stock settlement. Once the first page can
  be written there, recovery uses the restored links exclusively. No
  reallocation of the queues or read of spent rank bytes.
- [Overlay](overlay.rs) checks `4m <= n+16` and `end <= min(4m,n)`.
  It excludes the metadata and wide paths. The ordinary induction arena
  requires `5s + 4(3s+3) = 17s+12` words. Stock needs the larger of this
  and `m`. Overlay needs the larger of this and `end/4`, so the logical
  size never exceeds stock. A late refusal can grow back to the stock
  requirement. The same growth policy can retain capacity above the
  logical extent. Neither method introduces a new page allocation or
  any storage proportional to the stream length.
- Only after construction checks does Overlay take the destination.
  It resizes to initialized `n+16` and uses
  `bytemuck::try_cast_slice_mut` on exactly `4m` bytes. Alignment or
  admission failure here wires ordinary links and returns a plain
  result. A borrowed link slice never survives an output resize.
  The page region is a disjoint mutable borrow in `edges`. At spelling
  the last use of the link borrow has ended. No failure after `take`
  can escape with the destination lost. Bytemuck 1.25.2 already exists
  in the tag lockfile. Overlay alone adds one direct dependency edge
  in its export. Adoption would need a dependency decision.
- Both use the original `PageSettlement<true>` and preserve carry across
  fragment boundaries. Independent tape permits `top=None`. The write
  ceiling is settled destination plus the remaining raw count.
  Settlement charges the maximum positive RLE shift as well as
  remaining unspelled bytes. Decline if that sum exceeds `2n`.
  The settling path grows initialized output only to `2n+16` and checks
  the final raw count and trailing run. A plain retry retains the
  release's separate rules for larger legitimate RLE expansion. No
  speculative output is published. The CRC comparison, multistream
  ordering, source errors and damaged-block handling are unchanged.

New Rust decoder modules forbid unsafe code. The paid edits add safe
calls outside existing unsafe bodies. The separate dump build inserts
observations inside some existing loops and never enters a paid binary.
[Source inventory](results/sources.tsv) checks all release inputs in
the export, records the exact changed-file set, and matches `examples/ab.rs`
and `src/placed/contiguous.rs` in every arm. No product, API, dispatch,
worker, pool or C4 changes in this branch.

## Positive and negative controls

Both [Q](results/q-exact.tsv) and [Overlay](results/overlay-exact.tsv)
record 79 identical comparisons, including 54 errors. Four executables
per comparison cover both layouts and stock. The nine inputs match
byte-for-byte against Python bz2 and lbzip2. The remaining cases check
the emitted prefix and the same public I/O kind and underlying error,
including block, bit and CRC details, on the same chunk schedule as
stock. Cases include short sources, injected I/O failures, header and
payload changes, early and late CRC faults, concatenation, periodic
inputs and expansion. Examples include a second CRC failure after
13 emitted bytes and a third after 900,013. This is finite differential
coverage. It gives no universal malformed-input proof.

| Witness | Q | Overlay |
|---|---:|---:|
| ×1 completed rank substitutions | 232/232 | 230/232 |
| h06 completed | 136/136 | 133/136 |
| text and five other guards attempted | 0 | 0 |
| Expansion cases reaching the new post-chase recovery | 3 | 4 |
| Periodic cases declining the new chase | 3 | 4 |
| ×1 suffix codes copied, all routes | 95,749 | 354,683 |

The [Q](results/q-witness.tsv) and [Overlay](results/overlay-witness.tsv)
instrumented witnesses also compare all bytes. Overlay's two ×1
exceptions, blocks 41 and 56, use stock. Q's small-alphabet expansion
takes stock too. Q adapts the internal retry-count assertion to count
both valid recoveries while retaining all byte and error checks. The
original fixture still observes one reconstruction and zero intact
retries. Additional cases exercise the intact route. Overlay uses the
original suite unmodified.

[Release tests](results/rust-tests.txt) passed 409 library tests and
7 `read_api` plus 1 `reader_panic` per arm on CPUs 0–3. Seven library
tests are ignored by the release. Initially Q had 408 passes and one
failure in the unchanged `parallel::plan_tests::the_policy_here`.
Linux exposed five CPUs while `available_parallelism` returned four
under the quota. The same test binary passed both the isolated check
and the full rerun with the visible set matched to the quota. All
paid measurements ran unrestricted.

## Code generation

[Q](results/q-code.tsv) and [Overlay](results/overlay-code.tsv)
each compare 13 selected symbols against their matching stock build.
The normalized instruction digest drops explicit nops and abstracts
RIP offsets and target addresses, so it cannot certify equal timing,
address mapping or control flow. Q differs at the rank dispatcher and
page wrapper. Overlay also changes both 17- and 18-bit chase functions.
[Per-instruction differences](results/chase-code.tsv) locate a zero
divisor guard on the completed-path `% m` calculation, with a cold
panic branch. J also moves `xchg %ax,%ax` padding. The 32-step inner
load chain is unchanged in the normalized sequence. It is misleading
to describe the entire chase as bit-identical or to credit fewer
dependencies. [Additional bodies](results/added-code.tsv) include the
new wrappers and closure code, also charged in the paid comparison.
