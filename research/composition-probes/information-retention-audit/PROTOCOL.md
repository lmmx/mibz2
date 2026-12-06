# Information-retention audit: frozen protocol

- Investigation: `decoder-composition--information-retention-audit` (mechanism `handoff-information-retention`)
- Base: `origin/master` `c1404883379632a077d1e8ecda2af8314863d4f2`
- Lead: `frontier/claims/decoder-composition.toml`, "Lead: information-retention audit" (6 December, 22:14),
  applying the third question of `docs/journal/2026-11-24-algorithm-level/essence.md`: which later
  operation is necessary only because an earlier stage failed to retain, or cannot cheaply exploit,
  information it already encountered?
- Frozen before any probe data, 6 December 2026.

## Question

The shipped decoder's handoffs for an Open block are:

1. Huffman symbols (`block::Symbols.syms`, scanner);
2. MTF/RLE2 (`runs::front` on the run route; `mtf::mtf` on the column route);
3. run records (`Runs.records`, `byte << 8 | len`, cut at 127);
4. Open construction (`open::Kernel::construct_capped`: first pass, endpoint elimination, dictionary);
5. the emitter (`open::lanes::walk`, four lanes from 16 rank-spaced anchors, then chunk permutation
   and tail stitch; else `open::emit`);
6. RLE1 and CRC (`rle::unrle_in_place`, `crc`).

A shortcut needs three things: its **spelling** (the bytes it emits), its **boundary rows** (where
it starts and where it returns) and its **final output position** (where its bytes land, pre- and
post-RLE1). For each, find the earliest station where it exists, in what form, and whether it is
discarded before a later station recomputes it.

The outcome is either one already-paid source of information that could be retained, or a precise
account of why the current interfaces do not supply it. It complements, and does not duplicate,
`decoder-composition--oracle-crossing-2x2` (which supplied quantity buys time); this audit asks
whether any plausible paid source exists for (a) each segment's code IDs in traversal order and
(b) each segment's exact final pre-RLE1 destination span.

## Method

Source reading at the base commit, citing `file:line`. Claims that the reading finds promising are
checked on a few real blocks, not a timing sweep:

- **Corpus:** Wikidata windows `w00`, `w05`, `w11` from `bench-data` `a0692452` (blocks extracted by
  `examples/windows.rs`; each blocks file passes `bzip2 -t`). All blocks of those windows.
- **Probe:** `probe/` (a crate depending on this repository's `mibz2` by path with the existing
  research feature `moonshot`; no root production edit). It recomputes each quantity from the
  station named and compares with the station that currently produces it. Exact equality is the
  only acceptance for an equality claim; counts are reported as counts.

Checks fixed in advance:

- **C1 (boundary rows before MTF).** Maximal L-run widths computed from the symbol stream alone
  (a non-run symbol plus the RUNA/RUNB group after it; a leading run group alone), with no MTF
  list, equal `open::maximal` over `runs::front_scalar`'s records, block by block. If equal, the
  Open retained set in L coordinates (`width <= LIMIT = 16`, plus the marked row) is fixed at the
  scanner's handoff; report n, maximal runs, retained rows m and thick strips.
- **C2 (spelling).** No probe unless the reading finds a station before construction that holds
  words; report the reading.
- **C3 (final position of the lanes' anchors).** Using the lanes' anchor rule (retained ranks
  `mark + k*m/16 mod m`, ranks in L order), compute each anchor's text position by a plain inverse
  BWT and report the 16 segment spans per block: their spread (max/min, coefficient of variation),
  the worst absolute error of the even-split estimate `n/16`, and the bytes the stitch moves
  (full 4 KiB chunks and the backward shift pass, derived from spans; the permutation's moved
  bytes bounded, not modelled). This decides whether a cheap estimate of (b) could replace the
  stitch, and prices what an exact (b) saves in bytes moved, not in time.

## Decision rule

- A station "supplies" a quantity only if the quantity is computable from that station's handoff
  with no step whose cost scales with a later station's dependent traversal (no LF/edge chase).
- An already-paid retainable source is reported only if it passes its check exactly on every
  probed block and is not already retained by an existing branch or investigation (prior-attempt
  rule: cite the closest).
- Otherwise the result is the precise account: for each quantity, the station that first creates
  it and the dependency that prevents an earlier one.

## Budget

At most 3 agent-hours and single-threaded CPU on at most the three windows above. No timing, no
workstation recipe, no queue entry, no root production edit, no spending. Stop on the budget, on
a decisive obstruction for all three quantities, or once each quantity has a verified station.
