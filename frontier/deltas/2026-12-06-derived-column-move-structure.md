claim: permutation-product-discovery--derived-column-move-structure
by: claude-code
outcome: done
evidence: frontier/atlas/products/2026-12-06-derived-column-move-structure.md; research/permutation-product-probes/derived-column-move-structure/INVESTIGATION.md; research/permutation-product-probes/derived-column-move-structure/data/SHA256SUMS; research/permutation-product-probes/derived-column-move-structure/data/native_repeats.tsv; research/permutation-product-probes/derived-column-move-structure/data/align_census.tsv

**What was asked:** Whether a Nishimoto–Tabei move structure over the derived column's runs (band index carried in the walk, 8-byte records, raw or d-balanced, branchy or branchless fast-forward) closes `derived_select_rle_u8`'s warm gap to packed edges on the 116 held-out Wikidata blocks at ≤ 0.75× routing bytes. Registration frozen at `94f25b65` before any code; Addendum A at `3a94fd0a`.
**What I found:**
- Exact everywhere: 105/105 synthetic, 900/900 random balancing stress, 696/696 held-out decodes.
- Native build (both cells valid): branchless `2d + 1`-record window arms run 1.273× (d = 1, 0.697× bytes) and 1.274× (d = 2, 0.614× bytes) warm and 1.03–1.05× cold against packed edges, versus `u8` 1.413× / 1.102× in the same run. The PASS bar (≤ 1.05× warm, ≤ 1.00× cold) is missed. The improvement over `u8` cannot be certified because both baseline runs had a VOID warm cell.
- Misprediction explains the earlier band arm's loss. At identical bands and fast-forward counts the branchless select is 1.55× faster warm than the branchy step (9/9 paired). Unbalanced bands fast-forward 47.7 bands per visit (max 838), so carrying the band index alone is 5.5× slower.
- Addendum A: removing fast-forward entirely (image-aligned refinement) collapses every block to one band per anchor (2.00× packed). Proof: at that fixpoint the map translates bands onto bands, so on a single cycle every width is 1, and with `c` cycles every width is at most `c`. Some fast-forward is intrinsic to any sub-anchor move layout here.
**What changed:** New standalone `#![forbid(unsafe_code)]` probe crate with record, raw data (both VOID baseline runs retained), census, disassembly counts and manifest; product receipt; dead-ends row. No `src/`, root `Cargo.*`, `bench/`, workflow or catalogue edits.
**What's next:** None on this map at the representation level. A SIMD compare of the window's ends is a micro-architectural question for decoder work. Constructor pricing stays under #2519's STOP; balancing adds 35–53 ms over 116 blocks on top of it.
**Caveats:** One 4-vCPU AVX-512 VM with 2 MiB private L2, which is not the routing receipt's Haswell (there `u8` was 1.17× native warm, here 1.41×). Verdict rests on the native build.
**Incidents:** none
**Utility:** 2 | Closes the move-structure route to the derived-column warm gap with a measured mechanism split (misprediction vs window select) and a proof that zero fast-forward forces per-anchor tables on single-cycle return maps.
