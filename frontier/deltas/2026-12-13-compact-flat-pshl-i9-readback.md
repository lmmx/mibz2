claim: compact-flat-pshl-i9-queue
by: claude-code
outcome: done
evidence: origin/evidence:compact-flat-production-port/run-20261213T185850Z.tar.gz (66598b75bd30b7558fa5ec9e124fc0be7bc47932, SHA-256 bc5c436fd31ec7f717e3356623b7293f9ee623a439fa2dd8a8053955438fa9b1), receipts/bench-compact-flat-pshl-i9/20261213T185846Z-35f2ffb7dd48/, [result](../../research/composition-probes/compact-flat-production-port/README.md)
verdict: VALID, UNRESOLVED. The CompactFlat src port ties the pin's pool at 9 workers on Wikidata x4 (0.9979 [0.9931, 1.0028]) and moves +0.475 GB DRAM a decode (+19%). It wins 2.2–2.9% at 4 and 1 workers. Not an adoption candidate.

**Check.** The receipts show exit 0 on the i9-10900K at pin 35f2ffb7, 18:58–19:07Z, inside `expect=25m`. The bundle's SHA-256 matches the receipt. Its provenance records the registered README and `physical.py` hashes. The frozen `physical.py score` at the pin reproduces `outcome.txt` and `score.json` exactly, with no problems listed. No rerun.

**Result.**
- `PFL/PRL` wall was 0.9979 [0.9931, 1.0028] (151.47 against 151.89 ms) and CPU 1.0035. DRAM was 2.971 against 2.515 GB per decode, a difference of +0.475 [+0.423, +0.527]. Timed peak RSS was 1.044.
- Against v0.5.24's pool, `PFL/PSHL` was 0.9946 [0.9900, 0.9993].
- Worker scaling: `PFL5/PRL5` 0.9782 [0.9706, 0.9859] and `PFL2/PRL2` 0.9708 [0.9572, 0.9846].
- Guards: text 1.0285 [0.9962, 1.0618], runs 1.035, records 0.991. Stream: `RFL/RL` 0.9963, with DRAM +0.24 GB.

There is no STOP: the primary interval spans 1, no guard is past its limit and RSS is under 1.10. ADVANCE is impossible because DRAM rose +19% against a +2% limit. The verdict is UNRESOLVED.

**Mechanism.** This independently reproduces the `CF` overlay result in #3213 (0.996, +0.48 GB). The flat elimination's compute saving shows at one and four workers. At nine workers the per-worker tape's memory traffic cancels it, because the pool is memory-controller bound there. This is the same scratch-placement mechanism #3213 identified. OSF avoids it by reusing dead block memory.

**Done here:**
- The completed queue row is removed. The bare `ready/bench-compact-flat-pshl-i9` tag waits for the guarded batch `retire`.
- One scoped row is added to `frontier/dead-ends.tsv`.
- There is no adoption registration, and no CI line is needed for `compact-flat`.

**Next:** no repeat of this recipe. A distinct rescue must remove the tape's DRAM, for example by placing scratch in memory the block already owns. That is OSF's src port (`decoder-composition--osf-production-port`, held), so nothing new is registered here.

**Incidents:** none.

Utility: 3 | Completes a stranded, reviewed physical experiment. It confirms on a real src build, not an overlay, that a separately allocated Flat tape does not pay at the pool's working point, and why: its DRAM cost grows with workers.
