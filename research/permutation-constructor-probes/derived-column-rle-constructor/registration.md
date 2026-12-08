# Registration: v4d bands as derived-column runs, and a direct run-coded constructor

Frozen on 6 December 2026 on `origin/master` `23148a226cd13c51be90c71c8ec79d27947e8be9`, before any
implementation, census or timing. Claim: `derived-column-rle-constructor`.

Premises (read, not re-derived): the derived-column routing receipt
[`2026-12-06-derived-column-routing.md`](../../../frontier/atlas/products/2026-12-06-derived-column-routing.md)
(`derived_select_rle_u8`, `r_D = 741,399` on the 116 held-out blocks), its investigation and probe
`research/permutation-product-probes/derived-column-routing/` (`DerivedModel`,
`DerivedSelectRleU8`, `consume_derived_select_rle_u8`), and the `v4d_endpoint_direct7` constructor
receipt [`2026-12-02-top3gram-v4-endpoint-induction.md`](../../../frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md)
(`surviving_bands = 741,512`; probe `research/permutation-constructor-probes/top3gram-flat-c32/`).

## Question

On `A = I(top_3gram) ∪ {orig_ptr}` and the 116 held-out Wikidata blocks: are `v4d`'s surviving
Side-0 bands exactly the F-bands of the derived column (the maximal runs that
`derived_select_rle_u8` stores), up to the primary-row handling, with every one of the 113
differences accounted for? If so, does a constructor that runs `v4d`'s discovery, table and
elimination and then writes `derived_select_rle_u8` directly from its bands (no per-anchor edges)
strictly beat `v4d_endpoint_direct7` and reach paid break-even with four-lane Open, charging all
construction, dictionary, primary-row exception and emission work?

## Stage 0: band/run alignment (structural census, no timing)

Definitions, per block:

- **Reference F-bands (independent of `v4d`).** From `v0_fl_chase`'s `FlatSpanMap` on `A`, remove
  the primary-row handling as `derived-column-routing` defines it (`Inside`: nothing;
  `OutsideMeeting`: drop the `orig_ptr` anchor at `mark`, restore anchor `r_split` to its full
  return word and successor `fl_D[r_split]`, re-index by the shift; `OutsideDisjoint`: drop the
  self-return anchor). Its F-bands are the maximal intervals of consecutive anchors `r` with equal
  word code and `next(r+1) = next(r) + 1`. Their count is `r_D`. `fl_D[r_split]` and the full
  return word are computed by chasing `FL` from `r_split` through `orig_ptr` to the next row of
  `I`, not read from `v4d`.
- **`v4d` bands.** The surviving Side-0 node list after elimination, in order: `(start, width,
  dst, code)`.

Accounting registered before data: `bands_v4d - r_D = Δ_orig + Δ_split + Δ_nonmax - Δ_merge` per
block, where `Δ_orig = 1` when `orig_ptr ∉ I` (its own anchor), `Δ_split ∈ {0, 1, 2}` is the
number of extra pieces created by `r_split`'s changed successor and word inside its reference
F-band (0 when that band has width 1, 1 at an edge, 2 inside), `Δ_nonmax` counts adjacent `v4d`
band pairs that are mergeable (same code, contiguous `dst`), and `Δ_merge` counts reference bands
that the primary-row change joins (expected 0). Predicted: `Inside` blocks `0`; `OutsideMeeting`
blocks `1 + Δ_split`; `Δ_nonmax = 0`.

Exact check: after canonicalisation (merge mergeable adjacent `v4d` bands; undo the primary row as
above), the `v4d` band list equals the reference F-band list `(start, width, dst, code)` on every
held-out block and on all 15 synthetic fixtures of `derived-column-routing` (all three primary-row
cases, periodic and multi-cycle). Report per-block counts of every term and every residue.

- If every difference is accounted for and the canonical lists are equal: the priced arm is
  `v4e_bands_rle_u8` below.
- If a residue is unexplained: record it, do not time, and STOP the direct arm with the residue as
  the finding (no rescue under this registration).

## Stage 1: arms and exactness (before timing)

| Arm | Construction (`C`) | Emission (`E`) |
|---|---|---|
| `ctrl_open_fwd_4lane` | as in `top3gram-flat-c32` | `emit_fwd_4lane_online` |
| `v4d_endpoint_direct7` | unchanged, frozen code | `consume_flat_c32_1lane` |
| `v4e_bands_rle_u8` | `v4d`'s discovery, table and elimination; then one pass over the surviving bands writing `off_run` (one byte per anchor), the unified `table` (block bases plus `(code << 16) | delta` per band), the word dictionary (`spans`, padded `spelling`, interned exactly as `v4d` does) and the primary-row rule | `consume_derived_select_rle_u8` |

`v4e` writes no per-anchor `edges`. Everything `E` reads is built inside `C`. Exactness, before
any timing: both new and old arms byte-identical to `mibz2::bwt::walk` on the 15 synthetic
fixtures and the 116 held-out blocks; guard corpora (`guard_runs`, `guard_random`, `guard_text`)
decode exactly or decline as `v4d` does.

## Stage 2: timing and decision

- Same run, interleaved, order rotated between repeats; pinned to one core; 7 repeats; `WARM` and
  64 MiB-evict cells; baseline x86-64 and `-C target-cpu=native`. Record machine, toolchain, cache
  sizes and load average. Quantity: per-repeat `C+E` summed over the 116 blocks.
- **Validity:** a cell is valid when `ctrl_open_fwd_4lane`'s `C+E` `max / min ≤ 1.25`. One retry
  per invalid cell; a second failure leaves it `VOID`.
- **PASS** requires at least two valid cells and, in every valid cell: (a) `v4e` median `C+E`
  strictly below `v4d`'s with at least 5 of 7 paired repeats lower; and (b) `v4e` median `C+E ≤
  1.00×` `ctrl_open_fwd_4lane` median `C+E` (paid break-even).
- **STOP** otherwise: constructor receipt under `frontier/atlas/constructors/`, a
  `frontier/dead-ends.tsv` row naming the failed condition, and the claim dropped. (a) without (b)
  is still STOP; it is reported as a measured saving, not a pass.
- Reported, not gated: phase split (`disc`, `tbl`, `elim`, emission-build), routing and full bytes,
  peak scratch, `E` alone.

## Budget and outputs

Six active work hours, local resources only (this session's 4-vCPU container); no workstation
queue, no spending change, no launch. Outputs: standalone `#![forbid(unsafe_code)]` crate in this
directory (copies of the two probes' modules, pinned by source SHA-256), `INVESTIGATION.md`
append-only record, raw per-repeat TSVs with a SHA-256 manifest, constructor receipt, delta and
claim update.
