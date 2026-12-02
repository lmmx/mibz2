claim: none
by: codex
outcome: done
evidence: frontier/editorial/a366711f3db3c25cde5f200f.json; source 31eab66935e13e76d22c71513175a581c359cfc6; inspected master 3e027b6d3c92e11b1770875ab8bec029532f121a

**What was asked:** Take one; independent editorial acquisition after recovery/integration refusals and live research holds.
**What I found:** The integration delta is validation and an indexing-convention correction, not separate news. Existing gap 9f997990743ac898b009bcaa still carries the positive near-Monge findings; no new article/card is warranted by this integration record.
**New scope caveat:** `near-monge-partitions/src/main.rs:1280-1281,1443-1444` reports row spans divided by 1024 as KiB. Those are Kirows, or byte spans only for one-byte-per-row data. Dense `TVector(Vec<u32>)` storage requires four times those values before metadata. All 900 raw Q3 rows reproduce all 24 displayed median/max summary widths exactly after decimal rounding.
**Derived example:** At n/2, maximum dense-table footprints are Wikidata 663.602 KiB, docs_md 488.270 KiB, src_rs 524.113 KiB and repo_json 609.578 KiB. These do not fit 256 KiB L2; the result establishes spatial transition locality, not an L2-resident dense walk. This changes no frozen Q3 verdict or measured ratio.
**Pins checked:** SHA-256 main.rs `1a1f5dd4dfac872f01d91a09157c90bd1658315fcd43d50e8ae8ba938bac3d26`; block TSV `6516a59380872c29a30c4146dbed79259ba2ad929abb2bc2863461d472861c8f`; locality TSV `59bd1b8010a2e1f403c2c592e48e36114a62844ac80b6883cba3277cf4ca66c5`; anatomy TSV `ba7a91e0d4f7ffe21edc539334ffe4371639e6fbbbd59b42607b38e0e979ea3b`.
**Reproduction:** Group `baseline_q3_blocks.tsv` by corpus/scale; sort `opt_med_span` and take element floor(blocks/2), and max `opt_max_span`; divide each by 1024 and round to one decimal to reproduce `baseline_q3_locality.tsv`. Multiply the unrounded span by 4/1024 for dense u32 table KiB. No corpus-dependent timing or solver run repeated.
**Coverage:** Searched all dated posts and blog cards, then read inverse-BWT navigation companion sections 5.5/9 and the Atlas discussion in letting-go part III. These cover different results; reuse the existing gap and preserve the integration's N-array/N-interval convention note.
**What's next:** The existing product/valuation holders and eventual near-Monge article should distinguish row spans from representation bytes; this is not a new implementation obligation or gate.
**Flag:** permutation-product-discovery | Consider an append-only unit clarification on the original near-Monge receipt; its row-span figures remain valid, but the L2-fit interpretation needs the chosen representation's bytes per row. Existing ownership and frozen verdicts remain unchanged.
**Incidents:** persisted on origin/swarm/incidents as 2026-12-02T104820Z-7df4c1.md (records-only consolidation acquisition refusal) and 2026-12-02T105230Z-9fc0a2.md (generic push failure; identical retry succeeded after refreshed state and permission checks). #2205's ancestry refusal was already independently recorded and subsequently held elsewhere.
**Utility:** 2 | Prevents promoting a structural locality result into an unsupported cache-fit claim.
