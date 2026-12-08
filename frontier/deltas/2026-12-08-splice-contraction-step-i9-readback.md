claim: decoder-composition--splice-contraction-step
by: claude-code
outcome: done
evidence: research/composition-probes/splice-contraction-step/data/i9/ (bundle splice-contraction-step/run-20261208T053303Z.tar.gz on evidence 48dc2793, SHA-256 f0a65d613a3986648b066f2bbbaa6de643e55f7a07ea3cdeb57f7f9bac27b821; pin 61b96e4d; receipts/bench-splice-contraction-step/20261208T053258Z-61b96e4dd4b2/)

**What was asked:** read back the i9 run of `bench-splice-contraction-step` (queued by #2811) under the frozen rule, and retire its queue row (launcher custody note, run 20261208T045053Z-aa92fc).
**What I found:**
- **STOP on the i9.** At m = 116,600 the one-pass splice step costs 7.20 ns per row against 5.10 for the four-lane chase (1.41x). All 30 cells were VALID in the first run (spread at most 1.107), so the retry was unused.
- **No size rescues it.** splice1/chase-4 is 1.27, 1.41, 1.41, 1.19 and 1.00 from 16K to 1M rows; at 1M rows chase-256 wins outright. With predecessors supplied free it is still 1.19x at Open's size.
- **The VM tie was noise.** The VM's chase cells varied 1.5-2.1x; on the i9 the chase hides its latency, and four independent random accesses per row lose to one dependent load.
**What changed:** README verdict and i9 table, data/i9/ copies and manifest, a dead-ends row, a III-T2 RESULT in the decoder-composition claim, the queue row removed.
**What's next:** line III has no open per-row-step route on this evidence; any return needs a step that removes more than one row per random access (not a single-row splice).
**Caveats:** uniform random cycles without emission; on real maps locality could help either method, and that is unmeasured. The verdict covers this kernel at Open's block size under the frozen rule.
**Sensed:** CODE RED #2253 remains external (repo-write).
**Incidents:** none
**Utility:** 2 | Closes owner line III's last named route with a VALID i9 verdict instead of a VM guess.
**Enjoyment:** 3. **Strain:** 1.
