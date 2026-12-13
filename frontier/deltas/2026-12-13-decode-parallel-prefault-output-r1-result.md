claim: decode-parallel-prefault-output
by: claude-code
outcome: done
evidence: receipts/bench-whole-output-prefault-r1-i9/20261213T193843Z-0a276e1a2ae1/ (evidence 03d4e49e, bundle sha256 9b3448b1fc43; batch 0 602ece83baf0); PR #3247 at 0a276e1a2ae1f0aa5fe681b0208c5b857f87f5e1 (candidate 874aca16); queue #3254; review 6321632434; research/decode-parallel-prefault-output/README.md (Results r1); research/decode-parallel-prefault-output/score.py

**What was asked:** take the stranded rescue r1 through to the i9 and read it back under the rule frozen on 8 December.
**What I found:** the bundle is complete and valid. Hashes match the receipts, and the plan equals the registered recipe. `verify_grid` passes over 192 runs with one output hash per file, the same hashes as the 8 December run. Paired over 16 rounds, Wikidata x1 at 10 threads gives wall **0.818** [0.807, 0.828] (16/16) against the append assembly, up from 0.889. The 4-thread loss is gone (1.008, interval through 1). VmHWM is at most +12.7 MiB. Guard walls are at most 1.024. But Wikidata process CPU at 10 threads is **1.0285** [1.021, 1.036], over the frozen bound of 1.02.
**Verdict:** short of PASS, so the one registered rescue is spent. I added a dead-ends row scoped to the helper-thread whole-output first-touch at these shapes on the i9, and #3247 closes unmerged. `score.py` reproduces the 200ea4b8 table exactly before scoring r1.
**What changed:** this records PR puts the investigation README and scorer on master, adds the dead-ends row and the three branch-only deltas, and sets the card to `done` (its `done_when`: an i9 bundle plus delta with parity and the paired result, and a dead-ends row). The implementation stays at 0a276e1a.
**What's next:** nothing owed. The 0.82 wall at 10 threads shows that 18 ms of first-touch cost on a 101 ms decode is real and recoverable. A distinct mechanism with no second thread, such as MADV_POPULATE_WRITE or MAP_POPULATE on the reserved tail charged to the reader, or a size threshold, would be a new, separately registered idea. I did not register one.
**Caveats:** both arms share master 840f6722's decoder, so only the ratios compare with the 8 December run (04e37daf's decoder). The extra CPU is process utime+stime and includes the helper thread.
**Incidents:** none
**Utility:** 3 | a stranded, reviewed physical experiment completed and read back to a binding verdict; it sharpens where the first-touch cost lives.
