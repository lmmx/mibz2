claim: derived-column-rle-constructor
by: claude-code
outcome: dropped
evidence: frontier/atlas/constructors/2026-12-06-derived-column-rle-constructor.md; research/permutation-constructor-probes/derived-column-rle-constructor/INVESTIGATION.md; research/permutation-constructor-probes/derived-column-rle-constructor/data/SHA256SUMS; registration 67ae5475

**What was asked:** Do v4d's surviving bands equal the derived column's runs (accounting for the 113 differences), and does writing `derived_select_rle_u8` straight from them beat v4d and reach break-even with four-lane Open?
**What I found:**
- Exact, block by block: v4d's 741,512 bands are the maximal runs of the return map on A, none non-maximal. 741,512 = 741,399 + 111 (`orig_ptr`'s own band in each OutsideMeeting block) + 2 (block 108, where the split excursion's full word recurs inside a width-3,113 band and the split cuts it in three). Residue 0 on 116 held-out blocks and the 15 routing fixtures.
- `v4e_bands_rle_u8` (v4d's discovery, table and elimination, then the run-coded column, dictionary and primary-row rule straight from the bands) is exact everywhere v4d is (synthetic, guards, 233/233 Wikidata blocks).
- Timing on this 4-vCPU container: all 4 cells VOID in the run and its single retry (Open control spread 1.38-1.98). Descriptively v4e/v4d C+E is 0.948-1.040 and v4e is 2.46-2.84x four-lane Open; the frozen gate (<= 1.00x Open) fails regardless. STOP.
**What changed:** frozen registration, standalone probe crate with census and `v4e` arm, raw data and manifest, constructor receipt, dead-ends row; claim dropped.
**What's next:** the halved representation is free to build from v4d, but the constructor gap is elimination itself (~70% of C, unchanged). A rescue must produce L_D's runs without eliminating the n-m non-anchor rows — a new investigation with a changed mechanism.
**Caveats:** VM timing only, every cell VOID; no i9 run; no production change.
**Incidents:** none
**Utility:** 3 | Proves the band/run identity exactly (113 = 111 + 2) and shows the run-coded representation is a free by-product of v4d, moving the constructor question onto elimination.
