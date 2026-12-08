# Constructor receipt: `wf1_wavefront_fused`: the derived column by an F-band wavefront with fused spelling

- **Date:** 2026-12-07. **Claim:** `permutation-constructor-golf--wavefront-factored-column-constructor`
  (mechanism `f-band-wavefront-column-constructor`). **Disposition: STOP.**
- **Target product:** `derived_select_rle_u8` plus dictionary on `A = I(top_3gram) ∪ {orig_ptr}`
  ([`2026-12-06-derived-column-routing.md`](../products/2026-12-06-derived-column-routing.md)).
- **Priced against:**
  - `v4d_endpoint_direct7`
    ([`2026-12-02-top3gram-v4-endpoint-induction.md`](2026-12-02-top3gram-v4-endpoint-induction.md));
  - `ctrl_open_fwd_4lane`;
  - with the same emission tables and consumer as `v4e_bands_rle_u8`
    ([`2026-12-06-derived-column-rle-constructor.md`](2026-12-06-derived-column-rle-constructor.md)).
- **Sibling:** [`2026-12-06-derived-column-wavefront-constructor.md`](2026-12-06-derived-column-wavefront-constructor.md)
  (STOP, 1.15–1.38× `v4d`).
- **Kind:** online, unpriced (no `frontier/atlas/catalog.json` row).
- **Frozen registration:** [`registration.md`](../../../research/permutation-constructor-probes/wavefront-factored-column-constructor/registration.md),
  commit `94485428`, SHA-256 `3cd337f8…63fb6`, frozen before any new arm, census or timing.
- **Record:** [`INVESTIGATION.md`](../../../research/permutation-constructor-probes/wavefront-factored-column-constructor/INVESTIGATION.md)
  §9. Raw i9 files are in `data/i9/`.
- **Decisive bundle:** on `evidence` `47804f7d`, `wavefront-column-runs/run-20261207T015325Z.tar.gz`,
  SHA-256 `66e21609…bc77`, at ready pin `f5678994` (#2576).
  - Attempt 1 at `b10d680b` crashed before any measurement: a missing corpus directory on the
    i9 path, repaired with one line and the rule unchanged (§8).
- **Input:** `wikidata.bz2` SHA-256 `82f65ace…c29915`; 116 held-out blocks.
- **Machine (decisive):** i9-10900K, one pinned core, `rustc 1.99.1`, baseline and native builds.

## Method

1. Seed `L`-run boundaries and move them by `F`-band shifts (#2561's wavefront). No `n`-entry
   table, no elimination.
2. Spell each derived run's word by `LF` back into `I`. A pair that hit after `t` moves already
   carries the first `t` letters, which are copied, and `LF` resumes at the seed row (fused
   spelling). The tails are walked in 8 interleaved lanes.
3. Intern the words, apply the primary-row rule and write `v4e`'s run-coded table.

#2568's factoring at `K = 1` was priced first and not timed, by the registered rule:
`F1/D1 = 1.578` once `rho_C` is built.

## Results

- **Exact:** byte-identical to `walk` with the run-coded column equal to `v4e`'s. This holds on
  15 + 14 fixtures, the guards and 233/233 Wikidata blocks, re-checked on the i9 for both builds.
- **i9, all 4 cells valid (spread ≤ 1.0028):**
  - `wf1/v4d` 1.143–1.144 baseline (0/7 paired lower), 0.970–0.971 native (7/7);
  - `wf1/Open` 2.53 baseline, 2.08 native.
- **Phases (WARM, baseline / native, ms):**
  - tables: 31.6 / 30.9 against `v4d`'s 51.2 / 48.9;
  - wavefront plus spelling: 214.2 / 166.5 against `v4d`'s elimination plus interning,
    161.0 / 157.6.
- **Peak scratch:** 6.9 MB against `v4d`'s 2.4 MB.
- **Diagnostics (ratios to `v4d`, baseline / native):**
  - `wf0`, unfused spelling: 1.29 / 1.07;
  - `wf1b`, grouped batching: 1.22 / 1.09.

## What it means

- **Closest wavefront constructor so far, still STOP.** Fused prefix copying is worth 23–36 ms
  and makes this the closest wavefront constructor to `v4d` so far. It wins with native codegen
  and loses without `POPCNT`. G1 requires every valid cell, so the result is STOP.
- **Open is out of reach.** On this route, construction alone is about twice Open's entire
  construction plus emission.
- **What would change it.** Popcount-free rank could remove the baseline penalty, which is about
  the gap between the builds. Reaching Open would need a constructor that avoids about 24M
  spelling `LF` steps altogether, not cheaper steps.
- **Container timings misled.** The container read 0.71–0.92× `v4d` (SCOPED), and the i9 did not
  confirm it. Container results for latency-bound elimination are not a proxy for the i9.
