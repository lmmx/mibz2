claim: decoder-composition--x4-core-ms-ledger
by: claude-code
outcome: done
evidence: research/composition-probes/x4-core-ms-ledger/README.md, research/composition-probes/x4-core-ms-ledger/results/i9-3604-utilisation.txt, research/composition-probes/x4-core-ms-ledger/results/vm-4w-run1.txt, research/composition-probes/x4-core-ms-ledger/results/vm-4w-run2.txt, research/composition-probes/x4-core-ms-ledger/findings.tsv
verdict: explained; elimination arm H not-adopted

**After the deferred tour, the Wikidata ×4 wall is total work over about ten cores, not a critical path.** In the frozen #3604 samples, qbase spends about 1513 core-ms inside the 146.76 ms call, keeping 10.33 cores busy. Every arm pair converts CPU into call time at a slope of 1/9.7 to 1/9.9. At that occupancy 84 ms needs about 865 core-ms, 43% less. No serial station, tail or wait is left to shorten; any lever pays at about 1/10 of its core-ms.

An instrumented qbase on the VM (4 workers, byte-exact against the public decoder, timer-free control within noise) apportions the work: Open construction about 39% (first pass 9, endpoint/wiring/induction finish 21, capture 9), reading about 22% (candidates 3, Huffman 11, MTF/RLE2 8.8), spelling and tile CRC about 21%, and first-touch provisioning of the fresh 838 MB destination about 17%, from a paired prefault oracle. Waits are 0.1%. No single stage supplies 43%.

Arm H advised the whole fixed-capacity destination with MADV_HUGEPAGE. That is safe here because the 0.5.31+ destination never grows, unlike #3466. Faults fell 99%, but in-API core-ms were 1759.4 against 1757.7: NO GAIN. The zero-fill cost moved to whichever block first touched each huge page. Under the fresh-buffer contract, provisioning is a floor to price; the i9 split between trap overhead and zeroing stays with #3478. No i9 spend, production, queue or release change.

Utility: 3 | Converts "what sets the wall" from hypothesis to a frozen-sample measurement and gives later levers a core-ms budget. The paired-gap/contraction lead targets the 21% construct finish.
