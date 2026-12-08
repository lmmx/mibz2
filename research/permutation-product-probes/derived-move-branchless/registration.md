# Registration: branchless balanced move structure on the derived run-coded column

Frozen on 6 December 2026 on `origin/master` `be83dcec9f9e69205a32dcb2bb445bfcb5f12809`, before
any implementation, census or timing. Investigation:
`permutation-product-discovery--derived-move-branchless`, mechanism
`derived-column-move-branchless`.

## Question

On the identical fixture of the
[derived-column routing receipt](../../../frontier/atlas/products/2026-12-06-derived-column-routing.md)
(`A = I(top_3gram) ∪ {orig_ptr}`, 116 held-out Wikidata blocks, fixed word dictionary), the
passing `derived_select_rle_u8` is `1.17–1.21×` slower than `packed_edges` warm. Its critical
path per anchor is two dependent loads (`table[r>>8] + off_run[r]`, then `table[g]`); packed edges
pay one. **Does a move structure (Nishimoto–Tabei) over the same bands, whose per-band record
carries the destination band and both fast-forward bounds so that the next band is computed with
compares and no further load, close that warm gap while keeping routing bytes within the
existing `≤ 0.75×` packed-edges gate?**

This is a representation-only prebuilt-consumer question. No constructor, adoption or production
claim.

## Premises (read, not re-derived)

- The bands are the maximal equal-word slope-1 pieces of `FL_D` on `[0, k)`; they equal the
  `L_D` runs plus the primary-row pieces (PR #2519, `741,399` runs on held-out blocks).
- `d`-balancing theorem (receipt `2026-11-30-return-band-balancing.md`): splitting any band whose
  image contains `c ≥ 2d + 1` interior input starts at the preimage of the `(d+1)`-st start
  terminates for any split order with `B_bal ≤ B_0 (1 + 1/d)` and leaves `c ≤ 2d`.
- Distinctness: the prior consumer witness (`2026-12-01-return-band-consumer-witness.md`) measured
  `d = 2` balanced bands on the same anchor set with a **looping fast-forward** (16 B/band,
  `ff_max ≤ 4`) at `1.76–1.93×` warm versus direct edges. That loop arm is not repeated as the
  hypothesis; one classical looped arm is kept as a same-run reference only.

## Arms (all on the same bands, same `spans`/`spelling`, same primary-row rule)

Controls (unchanged code, copied from `derived-column-routing` `src/main.rs`):
`packed_edges` (validity control), `derived_select_rle_u8` (incumbent), `ctrl_open_fwd_4lane`
(reference).

New, `d = 1` balanced (so `c ≤ 2`, next band `x' = dest + [r' ≥ b1] + [r' ≥ b2]` with
`b1 = start[dest+1]`, `b2 = start[dest+2]`, sentinel `k`):
1. `move_d1_soa10` — `u64` record `code | delta<<16 | dest<<32 | b1<<48` plus parallel `u16 b2`;
   branchless (10 B/band).
2. `move_d1_br` — same bytes and layout, fast-forward by two predicted branches.
3. `move_d1_p64` — one `u64` per band, 15-bit fields `code(14) | delta(15) | dest(15) | b1(15) |
   len1(5)` with `b2 = b1 + len1`; bands whose `c = 2` destination has `len(dest+1) > 31` are
   further split at the preimage of `b2` until a fixed point (exactness asserted; iteration cap
   64 passes; if the cap or a 14-bit code bound is hit the arm is reported **not constructible**,
   not repaired after timing). 8 B/band.
Reference: `move_unbal_loop` — unbalanced bands, `u64` record `code | delta | dest`, fast-forward
by a loop over a `u16 start[]` array (classical move structure).

Routing bytes count every record, bound, start array, initial-band word and the primary-rule
metadata; the dictionary is identical and reported separately.

## Exactness gate (before any timing)

- Every arm byte-identical to `mibz2::bwt::walk` on the 15 synthetic fixtures (periodic,
  multi-cycle, all primary-row cases) with `0xA5` poison prefill, and on all 116 held-out blocks.
- For every block and every row `r ∈ [0, k)`: the move step gives exactly `FL_D(r)` and the band
  containing it; after balancing every band has `c ≤ 2` (`≤ 1` effective for `p64` when
  `len1` would overflow).
- Census per block: `B_0`, `B_bal` (both variants), splits, passes, and the visit-weighted
  distribution of fast-forward counts `0/1/2` on the actual walk.

## Timing protocol

Corpus `wikidata.bz2` rebuilt from `origin/bench-data` via `bench/wikidata.py`, SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, verified before any run.
Same harness as the incumbent: `taskset -c 0`, 7 interleaved order-reversed repeats, warm
(per-block untimed warm-up) and cold (64 MiB eviction sweep) cells, baseline x86-64 and
`-C target-cpu=native`. Hardware recorded (this is a 4-vCPU cloud container, not the 2-vCPU VM of
the incumbent receipt, so only same-run ratios are compared).

**Validity:** per cell, `packed_edges` max/min `≤ 1.25`. One registered retry of a whole build if
any cell is VOID; VOID twice → descriptive only, no verdict from that cell. Also reported, never
used to rescue a VOID cell: median of per-repeat paired ratios.

## Decision rules (medians, valid cells only)

- **Byte gate:** routing bytes `≤ 8,496,132 B` (`0.75×` packed edges) for an arm to pass.
- **G1 gap closed:** a byte-passing new arm with warm `≤ 1.05×` packed edges in every valid warm
  cell and cold `≤ 1.00×` packed edges in every valid cold cell.
- **G2 improves the incumbent:** warm ratio to `derived_select_rle_u8` `≤ 0.95` in every valid
  warm cell, and cold `≤ 1.02×` the incumbent.
- **F1 falsifier (STOP for branchless move on this band set):** no new byte-passing arm has warm
  ratio to `derived_select_rle_u8` `< 1.00` in any valid warm cell.
- Mechanism readout (descriptive): branchless vs branchy at identical bytes isolates misprediction;
  `soa10` vs `p64` isolates unpacking ALU versus bytes.

## Budget

Implementation and exactness ≤ 3 h; one baseline and one native timing run (≤ 20 min each) plus
the single registered retry each. No workstation queue, no spending change. Code under
`research/permutation-product-probes/derived-move-branchless/`, `#![forbid(unsafe_code)]`; no
edits to `src/`, root `Cargo.*`, `bench/`, other probes or `frontier/atlas/catalog.json`.
