claim: permutation-product-discovery--depth-one-interval-tree-storage
by: claude-code
outcome: done
evidence: frontier/atlas/products/2026-12-06-depth-one-interval-tree-storage.md; research/permutation-product-probes/depth-one-interval-tree-storage/INVESTIGATION.md; research/permutation-product-probes/depth-one-interval-tree-storage/data/SHA256SUMS; registration 799ab983

**What was asked:** Campaign lead 5: priced as a stored representation, are depth-one canonical columns plus the ordered interval tree smaller than per-context routing tables, and is rebuilding a context's column from them on demand cheap enough to justify holding them?
**What I found:**
- Exactness: rebuilding `L_W` from `L_C` and `W`'s interval alone matched direct spelling on all 1,856 (block, trigram) targets of the 116 held-out Wikidata blocks; 1,392 per-block values reproduce `depth-one-routing-acquisition` exactly.
- All-letter pair: `2.445 n` bytes (`2.055 n` routing plus `0.390 n` succinct tree), so it is dominated by storing `L` (`1.000 n`), which determines it, even before `64.6 n` of per-letter dictionaries.
- Single letter against per-context tables: routing-only ratio `3.67×` at one context, `0.675×` at 16 (frozen `<= 0.75`, `K* = 16`); decode-capable ratio crosses at `K = 2` (`0.557×`), because a lower-ranked trigram's dictionary spells most of the block.
- On demand: the theorem's literal excursion walk costs `0.24–0.31 n` per context (fails the frozen `<= 0.10 n`); labelled band elimination from the stored bands costs `0.022–0.033 n` (passes). `L -> C` adds `0.100 n` once.
- Frozen verdict **PASS, narrowly** (`K* = 16`, D3 via band elimination). No current consumer wants more than one context, and decoding needs one decode-capable table, so this is not a decoder representation yet.
- Descriptive: decode-capable footprint is smallest at the bigram section (`0.286 n`, against `0.300 n` trigram and `0.352 n` letter).
**What changed:** frozen registration; standalone `#![forbid(unsafe_code)]` probe crate and `analyse.py`; raw TSVs with SHA-256 manifest; `INVESTIGATION.md`; Atlas product receipt. No `src/`, catalogue or queue edits.
**What's next:** Only a consumer wanting 16 or more contexts inside one first-letter section can use the stored column, net of `L -> C`. Candidates are lanes from distinct contexts and lead 6's composition-tree context choice. Building and deriving costs (timings) belong to lead 4's live investigation `derived-acquisition-by-composition`.
**Caveats:** Bytes and exact operation counts only, no timings. On-demand band-elimination counts are imported from the prior probe, not recounted. Contexts are the prior probe's top-16 trigrams inside one letter, and other context families are unpriced.
**Incidents:** Building the corpus needed `lbzip2`, which this container lacked (`examples/windows.rs` panicked until `apt-get install lbzip2`). One commit attempt was refused because I added attribution trailers that CLAUDE.md forbids. I re-committed without them.
**Utility:** 3 | Turns lead 5 into a settled price: the depth-one pair is a reconstruction theorem, dominated by `L` as storage and useful only for a many-context consumer that does not yet exist.
