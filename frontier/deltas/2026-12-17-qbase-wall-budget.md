claim: decoder-composition--qbase-wall-budget
by: claude
outcome: done
evidence: research/composition-probes/qbase-wall-budget/README.md, research/composition-probes/qbase-wall-budget/raw/, research/composition-probes/qbase-wall-budget/findings.tsv
verdict: census

**After the deferred tour, total work sets the wall, not the scan/placement critical path.** The frozen #3604 i9 run already shows ten cores saturated inside the call: in-call CPU/API was at least 10.33 for qbase at ten threads. A replay of the exact `Pool::take` discipline from measured per-block service times of the #3612 port leaves 0.45% in-epoch idle and 3.7% serial+idle at W=10, below the frozen 10% falsifier. Real four-worker runs agree, with 0.2–1.2% take-wait. Scheduling is worth at most about 5 ms of the 63 ms gap to 84 ms.

Measured per output byte on a VM worker, the Open construction is 32% (first pass 10, induction 17, wiring 5). The destination write path is 36%: spelling 17, 4 KiB first-touch faults 16 and CRC 2.5. Huffman is 12%, the front 9% and the tour's chase 8%. The edited length is 1.2%. Spelling costs about 3× the store floor, and prefaulting only relocates fault cost.

Within induction, elimination is 10% of the call. The whole link family (node build, elimination, wiring, chase) is 26%, the ceiling for link-avoiding contraction.

Reaching 10 GB/s at ten workers needs about 43% less work per byte. Early CRC and early length are capped at 2.5% and 1.2%. The next leads are an induction census before any paired-gap or contraction port, and the write path at the direct destination: 2 MiB pages, spelling compute, and non-temporal stores with register-held CRC. VM only; no i9, release or queue change.

incidents: none
