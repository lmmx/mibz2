# Constructor receipt: `v4e_bands_rle_u8` — `derived_select_rle_u8` written directly from `v4d`'s bands

- **Date:** 2026-12-06. **Claim:** `derived-column-rle-constructor` (programme `permutation-constructor-golf`).
- **Target product:** `derived_select_rle_u8` on `A = I(top_3gram) ∪ {orig_ptr}` (product receipt
  [`2026-12-06-derived-column-routing.md`](../products/2026-12-06-derived-column-routing.md)),
  priced against `v4d_endpoint_direct7`
  ([`2026-12-02-top3gram-v4-endpoint-induction.md`](2026-12-02-top3gram-v4-endpoint-induction.md))
  and `ctrl_open_fwd_4lane`.
- **Kind:** online, unpriced (no `frontier/atlas/catalog.json` row). **Disposition: STOP.**
- **Frozen registration:** [`registration.md`](../../../research/permutation-constructor-probes/derived-column-rle-constructor/registration.md),
  commit `67ae547594a884646056fa8f235edafeee2ec235`, SHA-256 `4d7fa8ea…2aec23`, before any code.
- **Record and raw evidence:** [`INVESTIGATION.md`](../../../research/permutation-constructor-probes/derived-column-rle-constructor/INVESTIGATION.md),
  `data/` with `SHA256SUMS` (census TSV, exactness logs, both runs' raw per-repeat TSVs, binary hashes).
- **Input:** `wikidata.bz2` SHA-256 `82f65ace…c29915` from `bench-data` `a0692452`; 116 held-out blocks, `104,398,845` B.
- **Machine:** 4-vCPU KVM container, Xeon @ 2.10 GHz (AVX2, 2 MiB L2/core), `rustc 1.99.1`. Not the i9.

## Stage 0: the 113 differences (exact, structural)

`v4d`'s 741,512 surviving Side-0 bands against an independent reference (`v0_fl_chase` per-anchor
map, primary row undone): every band is a maximal equal-word, slope-1 piece of the return map on
`A` (`Δ_nonmax = 0`), and `741,512 − 741,399 = 111 + 2`:

- **+111:** the `orig_ptr` anchor is its own band in every `OutsideMeeting` block (111 of 116;
  `Inside = 5` contribute 0).
- **+2:** block 108 only. There the split excursion's full return word `s1 s2` recurs, so `r_split`
  sits inside a reference F-band of width 3,113 and its changed word and successor (`s1`, into
  `orig_ptr`) cut that band in three. In the other 110 blocks `s1 s2` is unique in `L_D` (band
  width 1) and the split costs nothing.
- Residue 0 on all 116 blocks and the 15 routing fixtures (all three primary-row cases, periodic,
  multi-cycle). After removing the `orig_ptr` anchor and resolving `r_split` to its derived letter,
  `v4e`'s pieces equal the reference F-bands `(start, width, delta, word)` exactly: 741,399 bands.

## Stages 1–2

- **Exactness:** `v4e` byte-identical to `walk` (and to `v4d`, same dictionary) on 15/15 routing
  fixtures, 14/14 synthetic suite, the guard corpora (identical decline decisions) and 233/233
  primary Wikidata blocks, baseline and native.
- **Timing (all cells VOID, run and retry; control spreads 1.38–1.98):** `v4e/v4d` `C+E`
  `0.948–1.040` (2–5/7 paired repeats lower); `v4e/ctrl_open_fwd_4lane` `2.46–2.84×`; consumer `E`
  `1.20–1.34×` `v4d`'s. Routing bytes `5,847,585` vs `11,328,176` (`0.516×`); full `31.35` vs
  `36.83 MB`; peak scratch `2,539.5` vs `2,439.7 KiB/blk`.
- **Failed conditions:** no valid cell; break-even with four-lane Open (`≤ 1.00×`) fails by
  ~2.5× in every cell regardless of validity; strict improvement over `v4d` not shown.

## What it means

The derived column's runs are already produced by endpoint induction, so the halved routing
representation costs nothing extra to build — but also saves nothing: elimination (`prop`, ~70% of
`C`) is shared by both arms, and the per-anchor edge stores it replaces were never material. A
cheaper constructor has to obtain `L_D`'s runs without eliminating the `n − m` non-anchor rows;
that is a different mechanism and a new investigation.
