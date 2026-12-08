# Cut and glue: RLE1 and CRC across any first-return cut

- **Investigation:** `grothendieckian-synthesis--cut-cocycle-decoder`
- **Mechanism:** `cut-cocycle-rle1-summary`
- **Base:** `origin/master` `aec91bad03a0eaf2b3d88d672b58932b26a86a91`

---

## Frozen protocol (written before the checker ran)

### 1. Question

Two recent lines of work cut a decoder's sequential process into pieces:

- the interval cut and Open, which cut the forward walk at a kept set of rows, so the text is a
  concatenation of return words in the order of the first-return map; and
- the RLE1 boundary work, which asks what must cross a cut in the RLE1 finish.

Do these give one construction, in which RLE1 and the block CRC are carried across *any*
first-return cut, with a definite answer to the pilot's open question: what is the minimal
exact composable summary of a piece entered in an unknown RLE1 state? That question has two
parts. How many unbounded counters must the summary carry, given that the five-case summary
carries five? And how far into a piece does the entering state matter at all?

### 2. Material (paths at the base above)

- `research/synthesis/rle1-boundary-state-pilot/README.md`: the counting automaton
  (`4q + 1` states), the five-phase non-synchronisation of a constant run, and the open question
  on interval summaries.
- `frontier/atlas/products/2026-12-02-rle1-five-case-summary.md` and
  `research/composition-probes/rle1-boundary-summary/README.md`: the five-case theorem and
  closed-form homogeneous runs.
- `research/composition-probes/rle1-crc-transfer-summary/`: CRC composition with the pending-byte
  substitution.
- `research/synthesis/interval-cut-position-census/README.md` and
  `docs/journal/2026-12-05-algebra-of-computational-structures/interval-return-words-and-occurrence-queues.md`:
  the interval cut and its return words.
- `research/composition-probes/rle1-crc-piece-summary/` (VM STOP) and
  `frontier/deltas/2026-12-07-rle1-output-origin-result.md` (i9 STOP): the measured price of the
  RLE1 finish.
- `src/rle.rs` `unrle_scalar`: the rule checked against.

### 3. Form of result sought

(a) and (d) of the programme: a statement in which the walk's cut and the RLE1/CRC boundary are
one object (a monoid-valued cocycle over first return), a reformulation of the interval summary
whose first consequences are derived and checked, and a paper estimate of what it could move.
It is mathematics first; any computational claim is bounded by the prior STOPs above.

### 4. Checks that will establish it

`check.py` (standard library only) writes `report.txt` and must reproduce it byte for byte.

1. **Transcription.** The eager counting automaton agrees with a transcription of
   `unrle_scalar` on validity, output bytes and partial output on `RunUnfinished`, for every
   input over `q = 2` up to length 12 and `q = 3` up to length 8, and on seeded byte inputs.
2. **Normal form.** For every nonempty word in those ranges and seeded byte words, a
   closed-form normal form (head run, break, two tracks) reproduces all five cases' exit states
   and emitted lengths, computed independently by running the five representatives.
3. **Composition.** A composition rule on normal forms agrees with the normal form of the
   concatenation for all splits of every word in the exhaustive ranges, and is associative on
   all triples there.
4. **Counter lower bound.** Witness words are exhibited whose length vectors, all with the same
   first byte and the same five exit states, contain a rank-2 lattice grid; checked by
   evaluation, for every first byte `b` in `0..=255` over a two-letter alphabet.
5. **Cut and glue.** For every text and every set of cut positions in the exhaustive ranges, and
   for seeded byte texts and cut sets, decoding each piece's tail independently (from its
   synchronisation point) and gluing heads in order gives byte-identical output, the same
   bzip2 block CRC and the same `RunUnfinished` partial output as serial decoding.
6. **Cut sets are kept sets.** On every small BWT checked, cutting the forward walk at a kept
   row set gives the same pieces as cutting the text at the corresponding positions, for every
   kept set, including every contiguous interval.

Any failure is preserved in the record before a fix.

### 5. Budget

At most one working session (about three hours), checker under ten CPU minutes, no timing, no
workstation run, no decoder change. If a part fails, the record says so and stops there.

---

## Investigation log

(Appended below after the checker runs.)
