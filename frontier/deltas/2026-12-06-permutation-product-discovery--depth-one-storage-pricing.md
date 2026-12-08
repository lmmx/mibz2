claim: permutation-product-discovery--depth-one-storage-pricing
by: claude-code
outcome: done
evidence: research/permutation-product-probes/depth-one-storage-pricing/ (registration 444bdb76 frozen before data; frozen run source 61ea7c2a; INVESTIGATION.md; data/SHA256SUMS)

**What was asked:** campaign lead 5 — price depth-one columns plus the interval tree as a stored representation against per-context routing tables, by bytes and by the cost of rebuilding deeper columns on demand.
**What I found:** frozen verdict PASS on 116 held-out Wikidata blocks. Rebuilding every bigram and trigram column inside `C = I('"')` from the stored `L_C` alone was exact on all 55,355 columns (15.67M rows per family). Under the frozen byte model, `L_C` + its dictionary + the tree is 19.57 MB against 42.2 GB of per-context tables, which is dictionary-driven: by routing alone the stored pair is still 0.169x the trigram tables (5.77 against 34.15 MB). Against a single table (Top1) it is 0.698x (per block 0.56–0.77), so one stored `L_C` is smaller than the first table on every block. The rebuild of all depth-2 and depth-3 columns took 0.317x the plain walk (frozen control), but about 0.83x the shipped segmented walk (descriptive, order-sensitive control). Top1 took 0.31x and Top16 0.45x of the segmented walk.
**What changed:** new probe directory only; no production, catalogue or queue change.
**What's next:** a constructor for `L_C` should be priced against `R(C) + Dict(C)` = 19.36 MB and the 0.31x Top1 rebuild; that acquisition question belongs to lead 4's live investigation. `L_C` + `Dict(C)` alone spells the block (0.185x raw `L`, 0.737x run-coded `L`).
**Caveats:** VM timing, single thread, one corpus; the registered R control is the one-lane walk; no acquisition cost of `L_C` is charged anywhere.
**Incidents:** none
**Utility:** 2 | bounds what a stored depth-one router costs and confirms the reconstruction at Wikidata scale; acquisition remains the gap.
