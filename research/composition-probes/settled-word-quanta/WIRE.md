# F10. Spelling gets smaller while construction gets dearer

[O4 and F4h](wire.py) are the two choices committed in d144876f9,
priced on the first 117 Programs. Both test the same property. **An
edited short can contain its own exact length in the page code.**
When every short does, a code outside its area is necessarily a
LONG. The copy continues only if the word exceeds 128 bytes, and
the same event skips the CRC of the whole spelling. The failed
fast path still has to leave a valid ordinary renderer.

## Exact conditions

* [Ordinals](ordinal_layout.rs) allocate one to four 4-byte cells,
  class at `width * 512`. The ordinary literal table 0–255 survives
  unmodified. Its canonical short aliases are 512–767. The RLE1
  single-hop comparisons use a width-one test before editing. Every
  nonliteral raw entry has width ≥2. No code below 256 is issued by
  the new plan.
* Preserve every raw slot and all earlier guards. On successful
  edit, use the original row-reversion vector for the location of
  each new code. Redirect only that row to the next free cell in its
  **final** class. Width-zero edits may all designate 256, including
  more than 256 such edits. That aliasing begins only after successful
  editing. A late overflow simply invalidates the fast certificate.
  The scalar slot for each already-redirected row exists and the
  remaining appends have their original slots. An earlier refusal
  has made no redirects. Capacity exhaustion still retries the
  original dense image under [F7's rules](GROUPS.md).
* [Preparation](ordinal_ready.rs) restricts the live path to word
  lengths ≤16,384 and validates every LONG descriptor before any
  omission. In O4 an initial 128-byte read can see up to 111 bytes
  after the shortest LONG. One initialized 111-byte pad on the tape
  is sufficient. F4h instead makes a slab with 128 bytes and the
  length at the same index as each suffix slot. Such an index may
  be a dead edit but is never referenced as a LONG in that case.
* [Spelling](ordinal_page.rs) can clamp into the whole assigned
  block. With 4,224 bytes left the largest initial offset in a
  65,664-byte view is 61,440. The 256th possible store starts at
  most 4,080 later, below the u16 limit, and fits a 128-byte head.
  A continuation copies whole 64-byte groups with the two independent
  half stores in reverse order. The last group at the block boundary
  may still clip to its exact size. Committed length advances only
  by the true width. No other worker's slice is ever a legal guard.
* [Vector CRC](vector_fold.rs) keeps four XMM values and replaces
  scalar byte swaps with four actual byte shuffles. For r trailing
  gap bytes use a mask whose destination byte i reads byte i XOR
  15 within that lane only if this source index is ≥64−r. Otherwise
  the high bit requests zero. The mask is all zero on an empty
  gap. Thus the omitted suffix contributes nothing, even when
  read through a crossing load. [The earlier polynomial proof](TRIALS.md)
  still applies. The portable witness uses the previous four-lane
  expression and a software product.

[Capacity tests](ordinal_limits.rs) cover retry at the reserved
code, full width classes and a final edit that fails after an
earlier redirect. [Page checks](ordinal_edges.rs) include all
eight escape positions and 64 gap residues with canaries on both
sides. No new unsafe body or changed unsafe block.

## Unobserved builds

[Compiler and binary IDs](results/f10/arms.jsonl),
[emission paths](results/f10/routes.json) and
[added construction loops](results/f10/producer.json). The table
counts instructions in D / J for hot paths with no allocation.
It does not time a processor.

| Recurrence | Control | O4 | F4h |
|---|---:|---:|---:|
| Eight shorts | 88 / 88 | 68 / 71 | 68 / 71 |
| Stack references in eight shorts | 0 / 0 | 0 / 0 | 0 / 0 |
| First exception, 17–64 | 57 / 58 | 52 / 57 | 46 / 49 |
| First exception, 65–127 | 54 / 55 | 52 / 57 | 46 / 49 |
| First exception, 129–191 | 61 / 62 | 96 / 104 | 94 / 100 |
| Each further pair of 64-byte groups | 14 / 14 | 12 / 13 | 12 / 12 |
| Regular 64-byte CRC | 27 / 27 | 27–28 / 27–28 | 27–28 / 27–28 |
| Jump | — | 69 / 72 | 69 / 72 |
| Additional short insertion | — | 56 / 57 | 56 / 57 |
| Additional LONG insertion | — | 34 / 36 | 34 / 36 |
| Additional band translation | — | 13 / 13 | 13 / 13 |

The short path and regular CRC forecasts hold. The fixed-head load
does remove the address dependency for small LONGs. All four jump
cycles have eight polynomial products and four shuffles. The sole
grouped memcpy lies under a failed **rounded** reservation with a
successful exact one. Every nonterminal path from the first probe
to the next with a mark and 6–12 YMM stores is inline.

The additional table-construction loop is material. Even its
shortest non-allocating case extracts a class and a cell count,
updates the class cursor, writes a partial packed slot, pushes the
ordinary mapping, populates a second 16-byte array, and sets a tag.
The band pass extracts, translates, and reinserts the top 24 bits
of each record. These are additional costs on top of stock sealing.

## Cost decision

[Full charges](results/f10/prices.json) reproduce F9 on training
and apply it unchanged on held, then charge excess operations as in
F10 and F10a. Positive figures are **modelled x4 wall-ms saved**.
The middle column grants the producer its original price. No time
or processor-counter reading was taken here.

| Source | Programs | Paper D / J | With emitted kernel | Including construction |
|---|---|---:|---:|---:|
| O4 | Train | +0.464 / +0.338 | +0.324 / +0.036 | −0.126 / −0.475 |
| O4 | Held | +0.245 / +0.124 | +0.113 / −0.194 | −0.425 / −0.760 |
| F4h | Train | +0.448 / +0.322 | +0.342 / +0.082 | −0.106 / −0.421 |
| F4h | Held | +0.225 / +0.103 | +0.125 / −0.149 | −0.411 / −0.715 |

**Stop both.** The copy and the omission really do share a decision.
For the first O4 build, read and multiplication reductions are
44.43% / 42.20% on training and 39.36% / 37.05% on held, including
stock work when the width proof fails. But in J the extra
continuation instructions alone cost 0.517 x1 CPU-ms on training.
The insertion and band debits then add another 0.848 and 0.379 x1
CPU-ms. Removing the second dictionary construction would therefore
still need a cheaper action path on held data. These are scope limits
on this form of the proof. They are not a speedup measurement.

## Reproduction

Keep the previous reference rows and fixtures, use the same SQ_DIR,
and put the output of `wire.py code` in `$SQ_DIR/f10-code.out` for
binary identity checks. Run `lab.py --chunk c05` then
`census.py --corpus c05` first. For each F4 control verifier invoke
`stream` with the c05 stream, bytes, TSV destination and repeat 1.
See [the reference receipt](results/f10/c05.txt).

```sh
for split in held c07 c06 c05
do
  python3 "$p/admission.py" --split "$split"
done
python3 "$p/wire.py" code > "$SQ_DIR/f10-code.out"
python3 "$p/wire.py" verify
python3 "$p/wire.py" verify --portable
python3 "$p/wire_checks.py"
python3 "$p/wire_routes.py" > "$SQ_DIR/f10-routes.json"
python3 "$p/wire_producer.py" > "$SQ_DIR/f10-producer.json"
python3 "$p/wire_screen.py" --routes "$SQ_DIR/f10-routes.json" \
  --producer "$SQ_DIR/f10-producer.json"
```

## Final matrix

All [eight verifier builds](results/f10/verifiers.jsonl) passed.
[O4](results/f10/verified-O4.txt) and [F4h](results/f10/verified-F4h.txt)
include every block, the ten-worker direct comparison and the public
decode with fresh output. The 431-block original and 1,724-block
four-copy stream have the same ordered work on each repetition
apart from indexing and cold scratch initialization. The fixtures
include c07, c06 and c05. c05 has 462 blocks, above the 320–425
forecast. The [case digests](results/f10/mutants.txt) match the
[F4 baseline](results/f4/cases.tsv) for all valid inputs, errors,
direct refusals and budget checks. The [work files](results/f10/work.json)
agree across release layout and multiply method. Admission on
c07, c06 and c05 is respectively 1/358, 8/368 and 6/387.
The whole-stream CRC read savings on those three are tiny even
before charging setup. That is an actual generality limit.
