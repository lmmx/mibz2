claim: decoder-composition--inmem-low-threads
by: claude-code
outcome: partial
evidence: candidate 8efc8efeb2f0f1c9fc1c9bb249e9413063f0b40b on b51541890e385a26c55fa3d588abd122cd8e0a99; research/composition-probes/inmem-low-threads/README.md, vm/vm.jsonl and i9/

# The in-memory pool's joined front end on three and four cores only: a new candidate

**What was asked:** the first successor of `bench-inmem-lent-delivery-i9`'s LOSS: keep the two-thread gain on Wikidata, and remove `pattern`'s two-thread loss first.

**What I found:** the loss is start-up, not decoding. Both builds execute the same work on `pattern`, a 314-byte file; c72a380f makes its workers wait for each other after the scan. Scanning short inputs on the calling thread turned 1.020 into 0.957 on the VM.

**What changed:** the candidate keeps the shipped pool's thread arrangement and adds only the front end, at two and three threads. On the VM Wikidata takes 0.847 of the baseline's time at both, and none of the other files is slower beyond noise.

**What's next:** an independent review of `bench-inmem-low-threads-i9`, then one attempt. The forecast for Wikidata is 0.85 to 0.88 at two threads and 0.85 to 0.90 at three.

**Caveats:** no i9 sample of this candidate exists. The VM showed half of the i9's loss on `pattern`.

**Incidents:** none
