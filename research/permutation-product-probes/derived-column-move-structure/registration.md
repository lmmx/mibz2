# Registration: move-structure layouts of the derived run-coded column against packed edges

Frozen on 6 December 2026 on `origin/master` `47e459fffca0d3922de8b54babe964de285439f2`, before
any implementation, fixture build or timing in this investigation. Investigation:
`permutation-product-discovery--derived-column-move-structure` (draws on `derived-column-routing`).

## Question

`derived_select_rle_u8` (product receipt
[`2026-12-06-derived-column-routing.md`](../../../frontier/atlas/products/2026-12-06-derived-column-routing.md))
halves routing bytes against `packed_edges` (`0.516×`) and is faster cold, but is `1.21×`
(baseline) / `1.17×` (native) slower warm. Its walk state is the row `r` only, so every step
pays two dependent loads: `table[r >> 8]`/`off_run[r]` → band index `g`, then `table[g]` →
next row. A **move structure** (Nishimoto–Tabei) carries the band index in the walk state, so
the next band is read from the current record and only one dependent load remains, plus a
fast-forward when the image of `r` lies past the end of the destination band.

**Does a move-structure layout of the same `F`-bands of `FL_D` close the warm gap (to within
`1.05×` of `packed_edges`) while keeping routing bytes `≤ 0.75×` packed?**

## Precedent that shapes the arms (read, do not re-derive)

- [`2026-12-01-return-band-consumer-witness.md`](../../../frontier/atlas/products/2026-12-01-return-band-consumer-witness.md):
  on the **same** anchor set and the same `741,512` bands, a `d = 2` balanced `16 B/band`
  `BandReturnMap` (`top_3gram_band_1lane`, branchy fast-forward, `ff/vis = 0.662`, `ff_max = 4`)
  ran `1.76–1.93×` warm and `1.33–1.39×` cold against direct `4 B/anchor` edges. A move structure
  as such is therefore not new on this map; this registration tests **two untested layout
  mechanisms** that the earlier arm did not have:
  1. an **8-byte record** `[end, delta, dst_band, code]` (`u16` each) whose `end` field makes the
     fast-forward test read the record the next step needs anyway, so a no-fast-forward step is
     exactly one dependent load (the earlier arm split `band_lo` from `band_body`);
  2. a **branchless bounded fast-forward**: after `d`-balancing (`ff_max ≤ 2d`) the `2d + 1`
     consecutive records starting at `dst_band` are loaded together (addresses depend only on
     `dst_band`), the count `c` of their `end` values `≤ r'` is summed, and the record is chosen
     by conditional selects, so a fast-forward never costs a mispredicted branch or a second
     dependent load. The `0.662` ff/visit rate of the earlier arm makes misprediction the
     leading suspect for its warm loss.
- [`2026-11-30-return-band-balancing.md`](../../../frontier/atlas/products/2026-11-30-return-band-balancing.md)
  and `research/permutation-product-probes/return-bands-balanced/registration.md`: the `d`-balancing
  theorem (`ff_max ≤ 2d`, `B_bal ≤ B_0 (1 + 1/d)`, words and dictionary invariant). Reused, not
  re-proved; `ff_max ≤ 2d` is re-checked on every block.
- PR #2519 (`derived-column-rle-constructor`): the bands are exactly the derived runs and come
  free from `v4d`; the direct constructor STOPPED on cost. **This registration builds no
  constructor and does not reopen that STOP.** Incremental build cost from bands to each layout
  is measured and reported (below) so a later constructor question can price it.

## Fixture (identical to the routing receipt)

- Corpus `wikidata.bz2` from `origin/bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a` via
  `bench/wikidata.py`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`;
  frozen held-out last 116 primary blocks (`104,398,845` B). Hash verified before any run.
- Anchor set `A = I(top_3gram) ∪ {orig_ptr}`, derived model, primary-row rule, word dictionary
  (`spans`, padded `spelling`) and `copy_chunks_32` emission exactly as in
  `research/permutation-product-probes/derived-column-routing/src/main.rs` (copied into a new
  standalone `#![forbid(unsafe_code)]` crate here; that crate, `src/`, root `Cargo.*`, `bench/` and
  `frontier/atlas/catalog.json` are not edited). Unused arms of the copied harness (Wavelet
  Matrix, reverse, bit-packed and four-lane Open arms) are removed; nothing else in the shared
  fixture changes.

## Arms

All arms walk the same `F`-bands of `FL_D` (maximal row intervals with constant `F_D` symbol and
`FL_D` slope `+1`), emit the same fixture word code per step, and use the same primary-row
handling (start row and stop row; the start band index is precomputed offline).

| arm | role | layout and step |
|---|---|---|
| `packed_edges` | control | unchanged (`u32` per anchor, one dependent load) |
| `derived_select_rle_u8` | incumbent | unchanged (two dependent loads) |
| `move_br_raw` | mechanism 1 alone | unbalanced bands (`B_0`), 8-byte record, branchy `while r ≥ T[b].end { b += 1 }` |
| `move_br_d2` | mechanism 1, balanced | `d = 2` balanced bands, same branchy step (comparable to the earlier `16 B/band` arm) |
| `move_cmov_d1` | mechanisms 1+2 | `d = 1` balanced, 3 records loaded per step, branchless select |
| `move_cmov_d2` | mechanisms 1+2 | `d = 2` balanced, 5 records loaded per step, branchless select |

Record: `end` (exclusive end row of the band), `delta = (FL_D(start) − start) mod 2^16`,
`dst_band` (band containing `FL_D(start)`), `code` (fixture word code). Step from `(r, b)`:
emit `code_b`; `r ← r + delta_b (mod 2^16)`; `b ← dst_band_b`; fast-forward to the band
containing `r`. The table is padded with `2d + 1` sentinel records (`end = 0xFFFF`), charged.
Assert `k`, `B_bal` and every code fit `u16`; if any does not, that arm is reported as
inapplicable on that block and fails the gate (no silent widening).

**Bytes charged (routing):** `8 · (B_bal + pad)` + per-block start/stop metadata
(`size_of` the primary rule + 8). The shared dictionary is identical to all arms and reported
separately, as in the routing receipt.

## Exactness gate (before any timing)

- Synthetic suite of the routing harness (15 fixtures incl. periodic, multi-cycle and every
  primary-row case) for every arm, with `0xA5` poison prefill: byte-identical.
- All 116 held-out blocks, every arm: byte-identical decode to `mibz2::bwt::walk`.
- For every balanced arm and block, measured `ff_max ≤ 2d`; for every arm, total fast-forward
  steps and `ff/visit` are reported. Any mismatch stops timing and is recorded.

## Timing protocol and validity

Same as the routing receipt: one process per build (baseline x86-64 and
`-C target-cpu=native`), pinned to one CPU with `taskset`, 9 interleaved order-reversed repeats,
warm (per-block untimed warm-up) and cold (64 MiB eviction) cells, all six arms in the same run.
**Valid cell:** `packed_edges` max/min `≤ 1.25`. A build whose warm cell is VOID gets **one**
retry; both runs are retained.

## Decision rule (frozen)

Let `W(a)` / `C(a)` be an arm's median warm / cold time divided by `packed_edges` in the same
cell.

- **Byte gate:** routing bytes `≤ 0.75×` `packed_edges` (`≤ 8,496,132 B`).
- **PASS (gap closed):** some move arm passes the byte gate and, in **every valid** cell, has
  `W ≤ 1.05` and `C ≤ 1.00`, with both warm cells valid.
- **IMPROVE:** not PASS, but some move arm passes the byte gate and has
  `W(arm) ≤ W(derived_select_rle_u8) − 0.05` in every valid warm cell (both warm cells valid).
- **FAIL:** otherwise; the receipt names the failing condition.
- **INCONCLUSIVE (VOID):** a warm cell is VOID after its retry; no verdict on that build.

**Mechanism falsifiers (reported whatever the verdict):**
- *Misprediction hypothesis:* if `move_cmov_d2` is not faster than `move_br_d2` warm in every
  valid warm cell, the claim that branchy fast-forward is what the earlier band arm lost to is
  falsified for this layout.
- *Single-load hypothesis:* if `move_br_raw` (no balancing, one record per step when no
  fast-forward) is not faster warm than `derived_select_rle_u8`, removing the second dependent
  load is not sufficient on its own.

## Acquisition accounting (reported, not gated)

From the same in-memory bands (`fl_d`, `c_d`, codes), single-threaded, the incremental build time
of each layout (band-of-row map, `dst_band`, balancing, packing) summed over 116 blocks, with
the same quantity for `derived_select_rle_u8`, and peak transient bytes. Balancing split counts
`B_bal − B_0` per arm. These are offline prebuilt costs and are never added to consumer time.

## Budget and scope

Five active work hours, this container only, no workstation queue or spending, at most two
timed runs per build. Research-only: no `src/`, root `Cargo.*`, `bench/`, workflow or catalogue
changes. Outputs: source-pinned product receipt, raw per-repeat TSVs, census, SHA-256 manifest,
delta, and a dead-ends row if FAIL.

## Addendum A (frozen after attempt 1's timing, before this census was computed)

**Question:** does the **image-aligned refinement** of the derived bands — repeatedly split any
band whose image `J_j` contains an input-band start strictly inside it, at that start (the
`d = 0` limit of the balancing rule, so fast-forward is identically zero and every step is one
record load) — fit the byte gate? It terminates because every split adds a start and starts are
bounded by `k`.

**Census only, no timing.** Count `B_align` per block, check `ff_max = 0` and a byte-exact decode
with the branchy consumer on every held-out block, and price `8 · (B_align + 1)` plus the same
40-byte per-block metadata. **Decision:** if total routing bytes exceed `0.75×` packed
(`8,496,132 B`, i.e. `ΣB_align > 1,061,284`), the zero-fast-forward move layout is closed on this
map; otherwise it is a justified timing question for a separate registration (not run here).
