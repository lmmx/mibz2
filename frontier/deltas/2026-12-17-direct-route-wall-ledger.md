claim: decoder-composition--direct-route-wall-ledger
by: claude-code
outcome: done
evidence: research/composition-probes/direct-route-wall-ledger/README.md, research/composition-probes/direct-route-wall-ledger/PROTOCOL.md, research/composition-probes/direct-route-wall-ledger/results/run1-score.txt, research/composition-probes/direct-route-wall-ledger/results/runA-score.txt, research/composition-probes/direct-route-wall-ledger/results/runB-score.txt
verdict: positive

**Work, not ordering, sets the direct route's wall after the deferred tour.** This ran on the 4-vCPU VM at four workers on Wikidata ×4, for shipped 0.5.32 and the #3612 Qbase head. Workers were busy 99.4% of the epoch, pool waits were 0.2% and the candidate scan was 3% of call CPU. Both trees were WORK-BOUND under the frozen rule. The scan/placement critical path therefore cannot pay. At ten threads it is bounded at roughly 2% (derived).

Qbase's call CPU (1,711 ms) splits into inversion and program 39%, kernel provisioning of the fresh destination 18% (204.8k faults inside finish), finish-side spelling and CRC 17%, Huffman 11%, MTF/RLE2 10% and candidates 3%. Provisioning is MATERIAL on both trees (20% and 25% of kernel time). A `MADV_HUGEPAGE` destination arm cut faults 33× but missed the frozen W = 4 bar: 0.931 [0.902, 0.960] on 0.5.32 and 0.969 [0.954, 0.986] on Qbase gave NO-GAIN. Page zeroing remains, and that zeroing is a fresh-output contract cost. Call plus the caller's drop gave 0.879 and 0.914. All 126 timed samples matched the sequential decode byte for byte.

The VM shares imply that 84 ms needs about 43% less aggregate work. Most of it must come from construction (inversion and program) and the entropy front, not from spelling, placement or scheduling. An i9 user/sys and pool-wait ledger of the integrated 0.5.33 route is the open transfer question. No recipe was registered and no queue, release or src change was made.

Utility: 3 | First paired busy/stall/user/sys ledger of the shipped direct route and the Qbase port; falsifies the ordering lead at W = 4 and prices provisioning.

incidents: none
