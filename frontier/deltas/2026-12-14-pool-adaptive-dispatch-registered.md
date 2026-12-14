claim: decoder-composition--pool-adaptive-dispatch
by: claude-code
outcome: partial
evidence: candidate f6d79dc1c783464682b1553ad283135b006ace24; registration research/composition-probes/pool-adaptive-dispatch/README.md; recipe bench/cooperative/bench-pool-adaptive-dispatch-i9.json; #3317 readback frontier/deltas/2026-12-14-pool-dispatch-i9-readback.md

**What changed:** the successor to #3317's BLOCK, per the owner decision of 14 December (#3336): recover the pool through proportionate adaptive dispatch.
- **First-touch:** the pool's output now goes through first-touch (`whole::assemble`, via a pull cursor over the chain). #3317 lost most of its margin to the serial whole-`Vec` copy, and first-touch is now the shipped path.
- **Size gate:** the pool runs only from 8 MiB of input. That lies between the 1.19 MB text loss and the 11.9 MB Wikidata win.
- **No `unsafe` added.** The fallback is the shipped first-touch path.

The §2c screen is frozen before data. It compares the shipped `decode_parallel` with the candidate at 4/10/20T unpinned on Wikidata ×1, text ×8 (the losing text stream above the gate), and text and random below the gate. The self-check arm reads no sysfs.
**What's next:** the screen needs an independent exact-head review (FIT TO QUEUE) and green CI, then the run card, queue row and readback. A pass leads to the paired bench, C6 review and 0.5.27. Nothing here merges to master during 0.5.26's stale-path window.
**Incidents:** none
