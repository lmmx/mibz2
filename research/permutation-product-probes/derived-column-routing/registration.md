# Registration: rank/select-coded derived column versus packed edges for the trigram return map

Frozen on 6 December 2026 on `origin/master` `e200bdcdd89e8db1b36cd63b4fc9e057143acb9b`,
before any implementation, fixture build or timing. Claim: `derived-column-routing`.
Background and the derivation of this question:
[`context-sections-derived-bwt-experiment.md`](../../../docs/journal/2026-12-05-algebra-of-computational-structures/context-sections-derived-bwt-experiment.md).

## Question

On the archived trigram section `A = I(top_3gram) ∪ {orig_ptr}`, holding the anchors,
excursions, emitted words and word dictionary fixed, does a **coded derived column** (word codes
in row order; each next anchor computed by rank or select) beat the existing **packed edges**
(one 32-bit load per anchor packing `(word code << bits) | next anchor`) on routing bytes,
without an unacceptable consumer slowdown?

This tests a representation only. It is not a constructor, decoder-adoption or production claim.

## Premises (read, do not re-derive)

- Derived-BWT theorem (journal §1.1): the rows of a context interval `I(w)`, in order, are the
  BWT matrix rows of the derived word over return words ordered by their complete return words;
  first return of LF to `I(w)` is LF of the derived column, and the emitted word is the derived
  letter. Checked on 2,550 random primitive cyclic texts.
- Precedent (journal §0.1): the supplied packed table decodes the 116 held-out blocks about four
  times faster than four-lane Open on the 2-vCPU Haswell VM
  ([kgram flat frontier](../../../frontier/atlas/products/2026-12-01-kgram-flat-frontier.md)).
  That result is context only, not this experiment's control.
- Backward-trie constructors (`v2`, and `v3_level_bwt`, which is the batched constructor of
  journal §2) are measured and stopped or superseded. This registration builds no constructor.

## Fixture

- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data`
  `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a` via `bench/wikidata.py`, SHA-256
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; the frozen held-out last 116
  primary blocks (`104,398,845` B). Verify the hash before any run.
- **Reference product:** `top_3gram_flat_c32_1lane` exactly as built by
  `research/permutation-product-probes/kgram-flat-frontier/` (`FlatSpanMap`: `edges`, `extra`,
  `spans`, padded `spelling`; consumer `consume_flat_c32_1lane`). Build it offline; construction
  is not timed in this registration.
- **Code location:** a new standalone crate under
  `research/permutation-product-probes/derived-column-routing/`, `#![forbid(unsafe_code)]`, public
  `mibz2` API only. Reuse the `kgram-flat-frontier` builder by copying or by read-only path
  dependency; do not edit that crate, `src/`, root `Cargo.*`, `bench/` or
  `frontier/atlas/catalog.json`.

## Exactness gate (before any timing)

1. **Derived column reproduces the fixture.** For every held-out block, build the derived column
   on `I(top_3gram)` alone, apply the primary-row rule below, and check that it gives **exactly**
   the fixture's successor and word code for every anchor, and that a full decode is
   byte-identical to `mibz2::bwt::walk`. Report per-block counts.
2. **Primary-row rule.** Classify each block and handle it as stated:
   - `orig_ptr ∈ I(top_3gram)`: nothing to add.
   - `orig_ptr ∉ I(top_3gram)`, on an LF cycle that meets the interval: one excursion is split at
     `orig_ptr` into two; record one exception (the split excursion's two halves, their word codes
     and successors).
   - `orig_ptr ∉ I(top_3gram)`, on a cycle that never meets the interval: a separate self-return
     whose word is that whole cycle; record it as one exception.
   Report how many held-out blocks fall in each case. If a case occurs that this rule does not
   reproduce exactly, stop and record it: the theorem's statement must be corrected before any
   timing.
3. **Multi-cycle and non-primitive blocks** are checked by the same harness. A mismatch is
   reported as a scoped failure of the theorem on that block class, not patched around.
4. **Synthetic suite:** reuse the `kgram-flat-frontier` synthetic fixtures for the `top_3gram`
   mask, plus at least one constructed block for each primary-row case.

## Arms

All arms decode the same anchors and emit the same words from the same `spans` and `spelling`;
only the successor computation differs.

| # | Arm | Successor | Notes |
|---:|---|---|---|
| 1 | `packed_edges` | one dependent `u32` load from `edges` | the control; the existing `consume_flat_c32_1lane` |
| 2 | `derived_select` | `select_c(L_D, i − C_D[c])` (forward) | word code `c` stored per anchor or found from the anchor's bucket; report which |
| 3 | `derived_rank_rev` | `C_D[c] + rank_c(L_D, i)` (LF direction) | reverse fill into a pre-sized buffer; include only if compatible with 32-byte chunk copy, otherwise record why it was omitted |
| 4 | `ctrl_open_fwd_4lane` | — | reference only |

Code columns may be bit-packed or byte-aligned; each layout tried is a variant of arm 2 or 3 in
the same append-only record, not a new registration.

## Measurements

**Routing bytes** (the gated quantity): for `packed_edges`, `4 * edges.len() + 4 * extra.len()`
(the fixture's `struct_B`). For a coded arm: the code column, every rank/select or bucket-lookup
structure, `C_D`, and all primary-row exceptions, including padding and per-block metadata.

**Full footprint** (reported, not gated): routing bytes plus `8 * spans.len() + spelling.len()`,
identical across arms.

Decompose each coded arm's routing bytes into code bits per anchor, successor bits removed and
support bytes added. Also report per block and in total: dependent loads per anchor on the chain;
derived-column run count and alphabet size (descriptions of the band representation only, not
routing-cost predictors); consumer time.

## Timing

- `packed_edges`, every coded arm and `ctrl_open_fwd_4lane` are timed **in the same run** on the
  same machine, interleaved, order-reversed between repeats. Earlier receipts are context, never
  the control.
- Pinned to one core; 7 repeats; warm and 64 MiB-evict cells; baseline x86-64 and
  `-C target-cpu=native` builds. Record the machine, toolchain, cache sizes and load average.
- **Validity:** a cell is valid when the `packed_edges` control's `max / min ≤ 1.25` in that cell.
  One retry per invalid cell; a second failure leaves the cell `VOID`, reported as such.

## Decision rule

- **Pass:** a coded arm has routing bytes `≤ 0.75 ×` `packed_edges` **and** median consumer time
  `≤ 1.25 ×` `packed_edges` in every valid cell, with at least two valid cells.
- **Stop:** if no coded arm passes, close the routing experiment. Write the receipt and a
  `frontier/dead-ends.tsv` row naming which condition failed (saving too small, or successor
  reconstruction too slow). Build no constructor.
- **After a pass:** register a constructor question separately (code-only construction plus one
  counting pass, against `v4d` and four-lane Open). Nothing in this registration authorises it.

## Budget

Six active work hours cumulatively across holders, on local resources already available to the
taker. No workstation queue, no spending change, no new launch.

## Outputs

- Append-only investigation record and raw per-repeat TSVs under this directory, with a SHA-256
  manifest.
- One receipt `frontier/atlas/products/YYYY-MM-DD-derived-column-routing.md` with the exactness
  counts, primary-row case counts, byte decomposition, timing table and verdict.
- One delta; claim status updated in the same PR.
