claim: permutation-constructor-golf--derived-column-wavefront-constructor
by: claude-code
outcome: dropped
evidence: frontier/atlas/constructors/2026-12-06-derived-column-wavefront-constructor.md; research/permutation-constructor-probes/derived-column-wavefront-constructor/INVESTIGATION.md; research/permutation-constructor-probes/derived-column-wavefront-constructor/data/SHA256SUMS; registration e6527384; evidence 18d44b5b (bundle SHA-256 29682f00…19e41)

**What was asked:** price a complete derived-column constructor from #2561's F-band wavefront and #2568's factoring, every open cost charged plus exact emission, against v4d and four-lane Open, frozen before data, decided on the i9.
**What I found:**
- `w5_wavefront_rle_u8` builds `derived_select_rle_u8` in run space (no n-entry table, no elimination) and is exact on 233/233 blocks, fixtures and guards; its census reproduces #2561 (13,561,102 moves vs 13,561,070).
- Two-ended fusion: a derived run shares its last h letters with both neighbours; spelling from the deeper side walks 23.57M LF steps (34.52M unshared).
- #2568 at K = 1 saves nothing in run space (C′ has 937,561 runs, 19.10M + 4.14M hops vs 23.33M).
- i9, 4/4 valid cells: 1.146× v4d native, 1.379× baseline (no POPCNT), 0/7 paired lower; 2.46–3.00× Open. STOP on both registered conditions. The VM's native 0.84–0.97× did not transfer.
**What changed:** frozen registration, probe crate with `exact5`/`bench5`/`phases5`/`factor5`, recipe `bench-derived-wavefront` (#2578), queue row (#2580, now removed after readback), i9 evidence read back, constructor receipt, dead-ends row.
**What's next:** nothing on this mechanism. Words that avoid per-byte spelling (multi-context K ≥ 2 on a multi-context product) are the only factoring route left; the sibling #2576 is an independent replication with its own i9 run.
**Caveats:** single context, single product; a SIMD/unsafe rank kernel (B5) was not tried.
**Incidents:** none
**Utility:** 3 | Decisive i9 negative for elimination-free derived-column construction, with the cost split showing exactly where it loses.
