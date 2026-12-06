# Registration: Coarser (`ff ≤ 1`) Move-Structure Balancing and Paid `v4e` Balancing Cost

Frozen on 6 December 2026 on `origin/master` `0bd367fbdb260fd16a899f7736b8d1ebd591c5f3`, before
any implementation, census, or timing.

- **Investigation:** `permutation-product-discovery--derived-move-warm-gap`
- **Mechanisms:** `coarser-move-balancing-ff1`, `v4e-paid-move-balancing`
- **Draws on:**
  - `frontier/atlas/products/2026-12-06-derived-move-branchless.md` (`0bd367fb`)
  - `frontier/atlas/constructors/2026-12-06-derived-column-rle-constructor.md` (`0bd367fb`)
  - `frontier/atlas/products/2026-12-06-derived-column-move-structure.md` (`0bd367fb`)

## Questions

1. **Part A — Coarser balancing (`ff ≤ 1`, one compare) and the warm ALU gap:**
   In `derived-move-branchless`, `move_d1_p64` (`ff ≤ 2`, two compares, `8 B/band`,
   `0.701× packed_edges` routing bytes) beat `derived_select_rle_u8` warm (`0.854–0.910×`) and
   cold (`0.930–0.955×`), but left a `1.215–1.365×` warm gap to `packed_edges` (`1.14–1.21×`
   descriptively with source-coordinate bounds `p64src`). Zero fast-forward (`ff = 0`) is closed:
   on single-cycle return maps it collapses to `B = k` (`derived-column-move-structure`, Addendum A).
   **Can a coarser `ff ≤ 1` balancing rule (one compare per step, 4 native `u16` fields = `8 B/band`,
   zero bit-masks, zero `len1` cap) terminate with bounded band growth inside the `≤ 0.75×`
   routing-byte gate (`≤ 8,496,132 B`, i.e. `B ≤ 1,061,300 ≈ 1.431 r_D`), and does removing the
   second compare and bit-unpacking close the warm gap to `packed_edges`?**

2. **Part B — Pricing balancing inside the paid `v4e` constructor:**
   `v4e_bands_rle_u8` (`derived-column-rle-constructor`) already produces the exact `741,399`
   derived `F`-bands as a by-product of `v4d`'s endpoint induction (at ~`2.5–2.8×` four-lane Open,
   STOPped against Open). In the offline prebuilt probes, `BTreeMap`-based `d = 1` balancing cost
   `35–53 ms` across 116 blocks (`~0.33 r_D` splits).
   **What is the exact operation, memory, and timing cost of `d = 1` balancing (and any byte-passing
   `ff ≤ 1` balancing from Part A) when priced directly inside `v4e` — comparing the `BTreeMap`
   worklist against an $O(1)$-per-split flat two-level bitset worklist — and does the faster
   move-structure consumer offset balancing in net `C + E` against `v4e_bands_rle_u8`?**

This is a research probe (exact theory, adversarial bounds, standalone prebuilt consumer witness,
and standalone paid constructor pricing). No `src/`, root `Cargo.*`, `bench/`, `frontier/atlas/catalog.json`,
or workstation queue edits. Part B prices balancing inside `v4e`; it does not reopen `v4e`'s STOP
against four-lane Open unless `C + E` actually clears `≤ 1.00×` Open.

## Premises (read, not re-derived)

- Base bands are the maximal equal-word slope-1 pieces of `FL_D` on `[0, k)`: `B_0 = r_D = 741,399`
  on the 116 held-out Wikidata blocks (`k = 2,831,933`, `packed_edges = 11,328,176 B`, `0.75×` byte
  gate = `8,496,132 B`).
- Pure `d = 1` balancing (`c ≤ 2`) guarantees `B ≤ B_0 (1 + 1/d) = 2 B_0` (`B = 984,452 = 1.328 r_D`
  on held-out; `p64` with `len1 ≤ 31` gives `B = 991,409 = 1.337 r_D`, `7,937,304 B = 0.701×`).
- `v4e` resolves the `r_split` wildcard piece to the exact canonical `741,399` `F`-bands before
  writing `RleU8Map` (exact match verified on 116/116 blocks in `2026-12-06-derived-column-rle-constructor.md`).
- Identity on any band partition with starts `S` and image starts `T`:
  `∑_x c(x) = |S \ T| = B - |S ∩ T|` and `Z := |{x : c(x) = 0}| = |S ∩ T| + ∑_{c(x) ≥ 2} (c(x) - 1) ≥ 1`.

## Part A: Contract, Theory, and Arms

### Stage A0: Exact theory and adversarial bounds (before Wikidata)

1. **Termination theorem:** prove that every strict-interior cut rule for `ff ≤ 1` terminates in
   at most `k - B_0` splits (since `B = |S|` strictly increases and `B ≤ k`).
2. **Worst-case growth dichotomy:** construct and verify (exhaustively on small single-cycle
   bijections and parametrically up to `k = 4096`) whether:
   - aligned `ff ≤ 1` rules (cutting `c ≥ 2` at `q1`, `q2`, or `min-c(q1, q2)`) admit constant-`B_0`
     single-cycle families with `Θ(k)` splits (linear blowup, unlike `d = 1`'s `O(B_0)` bound);
   - slack-interval `ff ≤ 1` (`t' ∈ [q1, q2]`, choosing `p = s_x + (t' - t_x)` inside `p ∈ T` or a
     `c(y) = 0` band to terminate cascades in one step) avoids blowup on those families or still
     admits a narrow-gap (`q2 - q1 = 1`) adversarial blowup family.

### Stage A1: Held-out Wikidata band-inflation census (116 blocks)

Evaluate four deterministic `ff ≤ 1` policies on the exact `741,399` base bands of the 116 held-out
Wikidata blocks (no timing yet; cap `8 * B_0` splits per block; hitting cap reports non-constructible):

1. `ff1_left`: when `c(x) ≥ 2`, cut at the preimage of `q1` (for `c = 2`) or `q_{⌊c/2⌋}` (for `c ≥ 3`).
2. `ff1_minc`: when `c(x) ≥ 2`, evaluate both `q_lo` and `q_hi` (`q1, q2` for `c = 2`; `q_{⌊c/2⌋}, q_{⌊c/2⌋+1}`
   for `c ≥ 3`) and pick the cut whose preimage `p` satisfies `p ∈ T` first, else minimizes `c(owner_img(p))`
   (breaking ties toward `q_lo`).
3. `ff1_slack`: when `c(x) = 2` (interior starts `q1 < q2`), inspect the contiguous preimage window
   `p ∈ [s_x + (q1 - t_x), s_x + (q2 - t_x)]`:
   - if any `p` in the window lies in `T` (existing image start), pick the first such `p` (zero cascade,
     `|S ∩ T|` rises by `+1`);
   - else if any `p` in the window lies in a band `y` with `c(y) = 0`, pick such a `p` (zero cascade:
     `c(y)` becomes `1`, `c(x_L) ≤ 1`, `c(x_R) ≤ 1`);
   - else fall back to `ff1_minc` on `{q1, q2}`.
   For `c(x) ≥ 3`, split at `q_{⌊c/2⌋}` (standard halving) until `c ≤ 2`.
4. `ff1_d1_then_slack`: first run standard `d = 1` balancing (`c ≤ 2`, guaranteed `≤ 2 B_0`), then
   apply `ff1_slack` to resolve every remaining `c = 2` band.

For every policy report per-block and aggregate: `B_0`, `B_ff1`, `B_ff1 / r_D`, `routing_B`
(`8 * B_ff1 + META_BYTES`), `routing_B / packed_edges`, splits, worklist pops, max `B_ff1` across
blocks (`< 65,536` required for `u16`), zero-cascade fraction, and visit-weighted `ff ∈ {0, 1}` counts.

### Stage A2: Prebuilt consumer arms and timing (same fixture as `derived-move-branchless`)

Controls (verbatim logic from `derived-move-branchless`):
- `packed_edges` (validity control, `11,328,176 B`)
- `derived_select_rle_u8` (routing incumbent, `5,847,585 B`)
- `move_d1_p64` (prior branchless move winner, `7,937,304 B`, `ff ≤ 2`)
- `move_d1_p64src` (Stage 2 source-coordinate `ff ≤ 2`, `7,937,304 B`)

New `ff ≤ 1` arms (built with the smallest-`B` constructible policy from Stage A1; if `B_max < 65,536`):
- `move_ff1_dst`: 8 B/band (`u64`: `code(16) | delta(16) | dest(16) | b1(16)`), 1 compare on destination
  coordinate `x2 = dest + usize::from(r2 >= b1)` (`b1 = u16::MAX` when `c = 0`).
- `move_ff1_src`: 8 B/band (`u64`: `code(16) | delta(16) | dest(16) | c1(16)`), 1 compare on source
  coordinate `x2 = dest + usize::from(r >= c1)` in parallel with `r2 = r.wrapping_add(delta)`
  (`c1 = u16::MAX` when `c = 0`).
- `move_ff1_struct_src`: identical bytes (`#[repr(C)] struct { code: u16, delta: u16, dest: u16, c1: u16 }`,
  8 B/band) to test whether native `u16` field loads avoid bit-shifts on x86-64.

Disassembly audit (`objdump -d`) on the native and baseline consumer functions comparing instructions
per anchor step, shift/mask count, critical-path ops after load, and stack spills.

## Part B: Paid `v4e` Balancing Contract and Arms

Standalone copy of the `derived-column-rle-constructor` harness (`research/permutation-product-probes/derived-move-warm-gap/v4e_probe/`
or integrated subcommand in the probe crate) pricing move-structure balancing directly from `v4e`'s
resolved `pieces` (after `WILD` resolution, zero extra passes over the BWT).

Controls (unchanged logic from `derived-column-rle-constructor`):
- `ctrl_open_fwd_4lane` (validity control & OpenCells reference)
- `v4d_endpoint_direct7` (direct edge constructor)
- `v4e_bands_rle_u8` (band-to-RLE constructor)

New paid constructor + consumer arms:
- `v4e_move_d1_btree`: `v4e` bands → `BTreeMap` worklist `d = 1` (`cap_len1 = 31`) balancer → `move_d1_p64src` consumer.
- `v4e_move_d1_bitset`: `v4e` bands → flat $O(1)$-per-split two-level bitset worklist (`src_bits`, `img_bits`,
  `img_id: Vec<u16>`, zero `BTreeMap`, reusable scratch) `d = 1` (`cap_len1 = 31`) balancer → `move_d1_p64src` consumer.
- `v4e_move_ff1_bitset` (included if and only if a Stage A1 `ff ≤ 1` policy passes the `≤ 0.75×` byte gate
  with `B_max < 65,536`): `v4e` bands → flat bitset `ff ≤ 1` balancer → best `move_ff1_*` consumer from Stage A2.

All scratch buffers (bitsets, `img_id`, `bands`, `work`, `rec`) are pre-allocated / reused in
`ConstructScratch` and fully charged in `peak_scratch_bytes`, `C` (with `balance_pack_ns` isolated),
and `C + E`.

## Exactness Gate (mandatory before any timing)

- Part A: 15/15 routing fixtures (all primary-row cases, periodic, multi-cycle) with `0xA5` poison
  prefill; 500 seeded random bijections (`k ∈ [4, 256]`) verifying `c(x) ≤ 1` and exact `FL_D` on
  every row for every `ff ≤ 1` policy; 116/116 held-out Wikidata blocks byte-identical to
  `mibz2::bwt::walk` plus exhaustive per-row `(r, x) -> (FL_D(r), band(FL_D(r)))` check.
- Part B: 15/15 routing fixtures, 14/14 synthetic suite, guard corpora (identical decline decisions
  to `v4e_bands_rle_u8`), and 233/233 primary Wikidata blocks byte-identical to `walk`, plus
  exhaustive per-row move check on all 116 held-out blocks.

## Timing Protocol

- Corpus: `wikidata.bz2` rebuilt from `origin/bench-data` (`a0692452`) via `bench/wikidata.py`,
  SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, verified before any run.
  (If `lbzip2` is absent, shim with `bzip2 -dc` as documented in `derived-move-branchless`; the
  libbzip2 oracle and corpus SHA-256 bind.)
- Harness: `taskset -c 0`, 7 interleaved order-reversed repeats, warm (per-block untimed warm-up)
  and cold (64 MiB eviction sweep) cells, baseline x86-64 and `-C target-cpu=native`.
- **Validity:** per cell, control (`packed_edges` in Part A; `ctrl_open_fwd_4lane` in Part B)
  `max / min ≤ 1.25`. At most one registered retry per build if any cell is VOID; VOID twice →
  descriptive only (never rescued by paired ratios, though median of paired ratios is also reported).

## Decision Rules (frozen before data; medians on valid cells only)

### Part A (`ff ≤ 1` balancing and warm gap)
- **A-BYTE PASS:** at least one `ff ≤ 1` policy achieves `routing_B ≤ 8,496,132 B` (`≤ 0.75× packed_edges`)
  and `B_max < 65,536` across all 116 held-out blocks.
- **A-G1 (warm gap closed):** a byte-passing `ff ≤ 1` arm achieves warm `≤ 1.05× packed_edges` in
  every valid warm cell and cold `≤ 1.00× packed_edges` in every valid cold cell.
- **A-G2 (beats `move_d1_p64`):** a byte-passing `ff ≤ 1` arm achieves paired warm ratio
  `≤ 0.95× move_d1_p64` in every valid warm cell and cold `≤ 1.02× move_d1_p64` in every valid cold cell.
- **A-F1 (STOP for `ff ≤ 1` on this band set):** either no `ff ≤ 1` policy passes A-BYTE, or no
  byte-passing `ff ≤ 1` arm beats `move_d1_p64` warm (`< 1.00×` in valid warm cells). Even on
  A-BYTE FAIL, Stage A2 still times the smallest-`B` `ff ≤ 1` arm (if `B_max < 65,536`) as a
  mechanism readout to separate ALU critical path from band-count inflation.

### Part B (paid `v4e` balancing cost)
- **B-PRICE:** report exact `balance_and_pack` ms, `% of v4e C`, `bitset / btree` speedup, and
  peak scratch delta across 116 held-out blocks.
- **B-NET PASS:** a paid `v4e_move_*` arm achieves `C + E < 1.00× v4e_bands_rle_u8` in every valid
  cell (balancing cost strictly paid back by the faster move consumer inside `v4e`).
- **B-OPEN (reference):** `C + E ≤ 1.00× ctrl_open_fwd_4lane` (expected FAIL given `v4e`'s shared
  elimination phase; recorded transparently).

## Budget

- Total session wall budget: ≤ 3 hours (lease 4 hours).
- Implementation, proofs, and exactness: ≤ 90 min.
- Timing: at most 1 baseline + 1 native run for Part A and 1 baseline + 1 native run for Part B,
  plus at most 1 registered retry per build on VOID.
- All new code strictly under `research/permutation-product-probes/derived-move-warm-gap/` with
  `#![forbid(unsafe_code)]`, `cargo fmt --check`, and `cargo clippy --release --all-targets -- -D warnings` clean.
- No workstation queue submissions, no spending changes, no edits to `src/`, root `Cargo.*`,
  `bench/`, other probes, or `frontier/atlas/catalog.json`.
