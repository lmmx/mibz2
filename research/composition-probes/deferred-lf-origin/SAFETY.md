# Direct LF emission review notes

This is an x86-64 research overlay. Review the generated files as well as
the transforms. The four staged sources have [fixed digests](locked.sources).
The staged crate adds a hidden method on a public trait. Neither the
method nor the nonportable module belongs in production in this form.

## Reachability and unsafe code

* The public input is a bzip2 stream. The two insertion sites in
  [overlay.py](overlay.py) use the same eligibility check in
  [readers.rs](readers.rs). Both require the AVX2 capability carried
  by Kernels and runtime BMI2. The invariant of Kernels is documented
  in src/lib.rs. Both sites precede the only calls of prepare_late.
  This call-site invariant matters for the dated16 control, which
  calls the private unsafe column routine. Keep those guards in review.
  Move them into that method before any wider use. The fused direct
  path also asserts both features at its own entry. All grouped moves
  and patch moves are reached inside an AVX2 + BMI2 function.
* The two transmutes copy equal-size fully initialized register values.
  Every bit pattern is valid in both types. Comparison, subtraction,
  movemask and bit deposit operate on registers. A rank of 1 through
  255 selects a live entry. The deposit index is masked below 64. The
  group and position masks put every subscript in bounds even if the
  rank invariant were broken. Arrays and slices have checked accesses.
* Only the byte-producing controls and the duplicate-name fallback use
  the spare-capacity length change in [split.rs](support/split.rs).
  Reserve max after clear, borrow exactly max slots, initialise a prefix,
  drop the borrow, set the length to that prefix. Checked additions stay
  within max. Digits and patches write every slot they claim. The grouped
  version writes one slot per successful iteration before incrementing
  its return count. No allocation or parallel reader can intervene.
  Early error paths cannot expose uninitialised slots. All two-byte
  arrays and walk buffers use initialised storage.

## Queue and link invariants

The head is separate. Of the chronological positions before next, exactly
255 bits are set. Each SIMD lane records, biased by 128, the number of
older-list ranks covered by the newest groups through that group.
Selecting rank k deletes its bit and appends the old head, increasing
only endpoints strictly below k. The offset from the end selects the
corresponding set bit in chronological order. Future positions are set
but come after all selectable positions. At a group boundary insert a
zero endpoint. At 2,048 entries pack live positions in increasing order
to positions 1 through 255. The write index is at most its source.
Partial packing first clears the future. Every new group call stays in
one physical group and ends before the next digit or patch.

The held code is always the next occurrence of one ordinal. Every
occurrence consumes one code. A spill creates exactly one new page
after 128 uses. The [directory bounds](README.md) also cover a spill
on the last row. Padding and unused slots are never read as real links.
The ordinal correction is only valid with injective used names. Two
used names for one byte force a stable chronological rebuild.

Compact EOB adds no byte. Each rank, patch or repeat digit accounts for
at least one row, so eligibility and a successful build imply a length
in 131,072 through 900,000. Bad original pointers fail before inversion
or taking the owned output. Every call restarts its queue and opens
each used directory afresh. Stale capacity has no semantic role.
The checked walk uses the stable permutation and the 512 ordered anchors
from the earlier tiled reader. From spacing of at least 256, at most
128 anchors occupy a tile. Tag 511 is free at every real row. At most
32 artificial layers fit after the padded final tile. The walker accepts
multiple cycles, including a single-row cycle at the original pointer.
RLE1, both CRCs, output ownership and delivery use the existing reader.

## What was exercised

* [Per-link and raw walk checks](data/direct.txt) compare all 28,595,282
  links and 82,805,766 raw output bytes in the direct checks. Of 440 cases
  199 returned an error. See [seams, ownership, small](late_checks.rs)
  for invalid patches, aliasing, repeated use and boundary coverage.
  [Ten corruptions](data/negative.log) were caught by the oracle.
* [Public differential](data/errors.json) against stock at one and four
  threads including malformed streams, prefixes, lengths, output hashes,
  error kind and block across five builds. [Fuzz](data/fuzz.txt) covers
  classic, read-api and pipeline on fused. No observed failures.
* [Release library tests](data/library.txt) use test-only staging from
  [validate.py](validate.py). [Miri](data/miri.txt) with strict provenance
  exercised only the small direct test. It says nothing about the full
  reader, dispatch on other platforms, or timing.
* At 700a948305ea1afbc7ba16538bb327d17e0b2cd6 the cold wrapper built
  all four readers, checked the real inputs and passed their full-output
  preflights. The outer ab run through all four external arms on random
  matched the registered ordering, four distinct executable hashes, the
  compressed input digest, length and output hash. This was a wiring
  check only. The cooperative projection drops the extra digest fields.

There is no independent B5 verdict here. These notes scope that review.
