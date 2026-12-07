# Worker-count recalibration for the 0.5.24 candidate (A6a V2)

The decoder pin is `fad4dc5a502772f5b7769812e6dcb4f7a0436919` on master. The published baseline
for the subsequent release preflight is v0.5.23 (`76f3a3ae8208501a0b73db6a90f485efc3deaea6`). Run
`bench-recalibrate-0524-a6a` from `bench/recalibrate-0524-a6a`. The recipe verifies its decoder,
Cargo files and `.github/ci_scope.py` against the pin.

## Why the sweep is required

One default-path software change has merged since v0.5.23 and survives on master: #2663
(`3b9b43ef`), the guarded A6a V2 output stage for Open-route blocks. It brings a guarded 1008/1024
output queue, packed `Slot8` slots with lazily derived counts, and a batched first pass for blocks
whose runs never repeat a symbol. It was adopted under the C6 registration
`research/composition-probes/a6a-v2-transfer/ADOPTION.md` on i9 wall time, with Wikidata 0.897–0.970
at 4–12 threads and Wikidata worker CPU −5% to −9%. It lowers what a worker spends per block on the
default OpenCells route: RELEASING §5c.1, "the kernel's work per block". So the sweep is mandatory.
#2341 and its revert #2394 cancel out. The other source commits since v0.5.23 (#1943 `cc2dfab6`,
#2616, #2668, #2669) are feature-gated research with ledger rows marked `experimental`.

At `fad4dc5a`, `src/`, `Cargo.toml`, `Cargo.lock` and `.github/ci_scope.py` are the same as at
#2663's merge, apart from those feature-gated additions.

## Frozen design and prediction

Reuse the 0.5.24 recalibration design unchanged (`docs/journal/2026-12-02-recalibration-0524-registration.md`),
which in turn reuses the 0.5.23 sweeps' design and decision rule. Only the recipe, output and
registration names and the decoder pin change. The recipe is `910642c3`'s, renamed and re-pinned,
merged onto master. The merge resolved two conflicts, each between independent additions: an
`examples/ab.rs` match arm and a `.just/bench.just` recipe list. Its harness changes to
`examples/ab.rs` (the `mibz2-oce-` arms) and `tests/recalibrate_arms.rs` are carried over
unchanged.

Keep the registered settings:
- pinned grid 4, 6, 8, 10 threads; unpinned grid 4, 6, 8, 10, 12, 16, 20;
- the three corpora (Wikidata x4, text, random) and twelve paired rounds;
- the existing placements, settles and occupancy arms;
- each placement as one Holm family at alpha 0.025, with the existing wall, RSS, byte and validity
  guards.

Seven and nine pinned threads are outside these families.

Prediction, recorded before the data: every shipped reference stays in both placement families
(THE CHOICE: none). The change cuts Wikidata per-block worker CPU roughly in proportion at every
count (i9: 0.93 at 4T to 0.95 at 10T) and leaves text unchanged. A uniform per-worker saving moves
every arm's wall time together rather than moving the knee. Where Wikidata plans are worker-bound
(DECODER.md), more workers stay useful, but the trims were already at or near their best counts.
No MONODROMY contention-model prediction was computed for this candidate (§5c.3). That is recorded
here as not run, not as agreement.

Record the physical bundle digest, run commit, decoder pin and both family verdicts.
- **ADOPTS:** carry the retune through its C6 review, then pin the final candidate for preflight.
- **VOID family:** it needs repair under the existing rule.
- **No adoption:** keep the trims and run the unchanged physical release preflight
  (`bench-release-preflight`) at `fad4dc5a` against v0.5.23.

Publication stays blocked until `bench/release_preflight.py verify` passes on exact-pin evidence.
