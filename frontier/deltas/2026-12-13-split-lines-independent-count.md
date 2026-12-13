claim: decoder-composition--split-lines-independent-count
by: claude-code
outcome: done
evidence: [independent recount](../../research/composition-probes/split-lines-independent-count/README.md), #3156 306c40e4d54b5a2d414ea602cc607017ee825783, III 5eb1f214317b78aaefbffaeea15f84f11d90efe0

Independent validation of #3156's carry counts. A separately written observer derives emissions from step order and counts distinct pieces per old 64-byte line directly. It matches all 341 rows of carried.tsv on lines, visits, unaligned cuts and peak held: 4,795,365 lines, 16,545 extra visits, 1.003450 overall, 1.005120 worst and 7–40 held lines. The identity is proved for any partition. Coalesced visits equal visits, so no consecutive same-line inflation occurs. #3156's own replay also reproduced byte for byte. This validates the granted correspondence only; discovery, cache and store costs remain open.

Utility: 1 | Confirms an exact count other work may build on; no new performance claim.
