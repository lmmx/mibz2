claim: decoder-composition--packed-pair-walk-l3
by: claude-code
outcome: done
evidence: research/composition-probes/packed-pair-walk-l3/RESULTS.md (registration frozen at 915482e2, amendments 1-3 before held-out); data/held_l3.txt, data/held_l2.txt

**What was asked:** raise output bytes per dependent load in the inverse-BWT chase toward the 10 GB/s budget (about 9.5 against Open's 7.7) by broadword packing, using the finding that loads in flight limit the chase: does selective pair doubling of Open's retained map pay, especially where the four-lane chase is lane-limited (maps beyond L2)?
**What I found:** BUILD-DOMINATES for both formats. One round lifts held-out bytes per visit from 7.72 to 13.3 (8-byte broadword records) or 14.1 (pair codes inside shipped 4-byte edges), and the free ceilings are real but modest (0.84x in the L3 proxy, 0.81x for pair codes per block), but every paid arm is 1.76x or more of the shipped walk. Each ceiling is worth 0.75-0.80 ns per row, which is the bare independent-gather floor on the VM, so no separate pass over the successors can pay. With warm maps the walk is not sold by bytes per load: 8-byte records alone cost 1.40-2.00x on identical visits.
**What changed:** new exact research crate research/composition-probes/packed-pair-walk-l3 (packed records, pair-code rounds, splice-based L3 proxy, warm-map timing protocol); dead-ends row.
**What's next:** only construction can supply a doubled map without the pass: can Open's construction emit pair codes for the thin-run residual for about 0.75 ns per row or less, using the successor it reaches while spelling each word? That, and the i9's gather-to-visit cost ratio, are open.
**Caveats:** one 2 MiB-L2 VM, wall clock; research copy of the shipped walk with no RLE1/CRC/delivery; the L3 proxy splices blocks, which code-starves pair codes there (stated before the run).
