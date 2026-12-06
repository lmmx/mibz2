# Constructor receipt: `w5_wavefront_rle_u8` — the derived column in run space by an F-band wavefront

- **Date:** 2026-12-06. **Claim:** `permutation-constructor-golf--derived-column-wavefront-constructor`
  (mechanism `derived-column-fband-wavefront-constructor`). **Disposition: STOP.**
- **Target product:** `derived_select_rle_u8` plus dictionary on `A = I(top_3gram) ∪ {orig_ptr}`
  ([`2026-12-06-derived-column-routing.md`](../products/2026-12-06-derived-column-routing.md)),
  priced against `v4d_endpoint_direct7`
  ([`2026-12-02-top3gram-v4-endpoint-induction.md`](2026-12-02-top3gram-v4-endpoint-induction.md))
  and `ctrl_open_fwd_4lane`; same emission tables and consumer as `v4e_bands_rle_u8`
  ([`2026-12-06-derived-column-rle-constructor.md`](2026-12-06-derived-column-rle-constructor.md)).
- **Kind:** online, unpriced (no `frontier/atlas/catalog.json` row).
- **Frozen registration:** [`registration.md`](../../../research/permutation-constructor-probes/derived-column-wavefront-constructor/registration.md),
  commit `e652738444eafdfeb5b76d8053c7fe060e459686`, SHA-256 `664d0cc3…cf5f3`, before any Wikidata
  census or timing. Implementation engineering used the train split only.
- **Record and raw evidence:** [`INVESTIGATION.md`](../../../research/permutation-constructor-probes/derived-column-wavefront-constructor/INVESTIGATION.md),
  `data/` with `SHA256SUMS`; decisive bundle on `evidence` `18d44b5b`
  (`derived-wavefront/run-20261206T182604Z.tar.gz`, SHA-256 `29682f00…19e41`), ready pin `ee1c8875` (#2578).
- **Input:** `wikidata.bz2` SHA-256 `82f65ace…c29915`; 116 held-out blocks, `104,398,845` B.
- **Machine (decisive):** i9-10900K, one pinned core, `rustc 1.99.1`, baseline and native builds.

## Method

No `n`-entry table and no elimination. Run-space rank records (L-run and F-band starts, one
16-byte record per 64 rows) give LF and `Λ⁻¹` as `y + off[rank(y) − 1]`. #2561's wavefront finds
`L_D`'s run boundaries: seeds at every L-run start and the gaps touching `A`; width-1 F-band
extinction at step 0; survivors chased depth-first in 8 lanes to their first hit of `A`'s interior.
Each derived run is then spelled by one LF walk, reusing as its suffix the bytes of the deeper of
its two neighbouring hitting chases (two-ended fusion), and interned; `v4e`'s emission path writes
the table.

## Results

- **Exact:** byte-identical to `walk`, `off_run` and bands identical to `v4e`, on 15 + 14
  fixtures, guards and 233/233 Wikidata blocks (re-checked on the i9).
- **Census (held-out):** 7,508,698 seeds, 5,842,297 die at step 0, 13,561,102 moves (#2561:
  13,561,070; +32 from touching cuts), 741,512 bands → 741,399 = `r_D`; spelling 34,522,238
  unshared, 23,573,168 walked + 10,949,070 reused with two-ended fusion.
- **#2568 factoring at `K = 1` (train census):** C′ = I(w[0]) ∪ {orig_ptr} has 937,561 derived
  runs and 19.10M word bytes; with 4.14M hops that is 23.24M vs 23.33M direct before a second
  wavefront — no saving.
- **i9, all 4 cells valid (spread ≤ 1.0053):** `w5/v4d` 1.379 baseline, 1.146 native, 0/7 paired
  lower everywhere; `w5/Open` 3.00 / 2.46. Phases (WARM): tables 31.3 / 27.6 vs `v4d` 47.8 / 49.9;
  wavefront + spelling + emission tables 267.4 / 213.6 vs `v4d`'s elimination + interning 160.6 / 157.5.

## What it means

Avoiding elimination does not pay on this product. The run-space tables are cheaper than `v4d`'s,
but walking ~23.6M LF steps for the spelling plus ~21M wavefront operations, each a rank lookup,
costs more than `v4d`'s ~12M band-elimination steps with grammar-handle words. Without `POPCNT`
(baseline x86-64) the gap widens by ~54 ms. Spelling every distinct word once is near this route's
floor (22.1 MB of distinct word bytes), so no tuning of the same walk closes a 1.15× gap. A rescue
would need words that are not spelled byte by byte (shared factors across contexts, i.e.
multi-context `K ≥ 2` on a different product) or a different machine model (B5 SIMD rank).
