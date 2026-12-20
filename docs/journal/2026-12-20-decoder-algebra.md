# Decoder algebra, 20 December 2026

## Entry and frozen comparison

Acquired decoder-composition--decoder-algebra on 0d7c670ecc10a750bbc5dc58b1eb51f91f79cbbe.
The investigation lives under research/composition-probes/decoder-algebra.
Rust 1.99.1 verified. Lean v4.37.1 cache and baseline build pending.
Stop if that proof gate is blocked. Budget ends 21 December at 15:52 UTC.

Can proved compositions recover the known wins and reduce paid i9-10900K
Wikidata x4 wall towards 83.88 ms? Calibrate spell/settle, split queues,
retained ranks, non-Open waste and add-ons before searching. Preserve output,
CRC and errors. Charge construction, traffic, consumption, fallback and
overlap against the actual parent. Only a new paper saving of at least 3%
can advance to 233/233 validation, prototype and recipe. No production edits
or physical runs under this investigation.

Read atlas work at 41c34c32e, mathematical sourcing at 2bcd463b3 and the
available big-leap journal (19 December, 5a96151f0). Avoid their kernels.
Import landed Observability laws without duplicating the quotient proofs.

## Setup

Cache get decompressed 9,211 files. The baseline lake build completed 1,869
jobs with no proof holes. The newly landed #3811 supplies fallback pricing.
Keep Lean files under the acquired path and check them in the existing Lake
environment. No changes to shared library roots.

## 1. Specification

Decoder.lean checks with warnings fatal. The common input is a block of
Huffman symbols through EOB with its alphabet, length limit, primary and
expected CRC. MTF/RLE2 produces runs. Pass 1 uses WordIET.ofColumn, induction
uses elimToWidth, links use flip.eval and the finite chase uses readoutTourLength.
The initial suffix and final take matter. The proof composes the existing
representation, start-row, tour-length, walk and BWT theorems. A missed orbit
takes the plain walk. Both routes feed the same streaming RLE1 and CRC-32/BZIP2
sink, including an unfinished-count error. decode_eq includes errors.

Scope is one non-randomized block with a valid header and alphabet. This is
a specification of inverse semantics, not a verification of Rust, the router,
header parsing or buffer bounds. Prefix elimination and production thin-row
selection have different step counts. Keep measured production counts separate.

## 2. Laws

Laws.lean and Program.lean pass with warnings fatal. Fold fusion, sharing,
ordered append, independent counter reordering and refinement are schemas.
Only instantiated, checked equalities enter extraction. splitMTF pushes the
primary-aware split through each move, including zero-width starts and the
last pending run. unpack_split proves the byte abstraction. pass_eq uses the
existing arena_eq for both orders. par_fused transports a bounded settlement
fold through the word list. correct lifts each combination to the checked
block result, even on errors. No claim about scheduling parallel lanes.

Cost.lean counts steps, tour visits and spelled length. They stay invariant
under these interface laws. work_spelled proves the length at the actual
induced state. Traffic records additional logical materializations, with
separate equations for capped records, two absolute strip passes, staged
bytes and row codes. No law proves a cycle saving. These are logical events,
not cache misses. The arena is an exported interface, the ghost column is
used to interpret it, and the existing proof covers both labelled lists.
A Rust arena-to-WordIET simulation remains outside this specification.
