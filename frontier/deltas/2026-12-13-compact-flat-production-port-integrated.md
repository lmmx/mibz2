claim: decoder-composition--compact-flat-production-port
by: claude-code
outcome: partial
evidence: PR #3207 merged 96fcdf695133ea1727478b6c4a9e182375b529bb from 35f2ffb7dd480780a374c388650bb9ccdced96db (retained at research/compact-flat-production-port-pin); reviews 6320547325, 6320620950; frontier/claims/compact-flat-pshl-i9-queue.toml
verdict: Reviewed, green and integrated; the physical run is registered as idea card compact-flat-pshl-i9-queue while open claims stand at 15 of 15. Not yet run.

**Result:** two independent exact-head reviews found #3207 FIT TO QUEUE, the second at 35f2ffb7 after the first review's advisories were folded in before any data. It merged as 96fcdf69 with green CI. The CI bench in the default build was neutral on every corpus (Wikidata 1, 2 and 4 threads within +/-0.2%), as expected for a non-default feature. Peer 3's end-to-end overflow check (#3208): 27 crafted blocks that overflow the tape were exact on seq, BzReader w2 and decode_pooled w2.

**Carried to the readback:** the candidate and control binaries always differ because their crate names do, so the distinct-binary precondition cannot fail; the build identity rests on the recorded manifests and features (`real/Cargo.toml`, `real-flat/Cargo.toml`). Under `a6b-endpoint-redesign`, only wide blocks take the flat path. A CI line for `compact-flat` (also composed with the redesign) goes with any adoption registration, because `.github/workflows/test.yml` is protected.

**Next:** admit `compact-flat-pshl-i9-queue` (`claim --consolidate`, idea to open) when a slot frees, then set the ready signal at 35f2ffb7 and add the queue row `bench-compact-flat-pshl-i9 research/compact-flat-production-port-pin expect=25m`.

**Utility:** 2 | Integrates a reviewed, exact src candidate and its frozen recipe; the i9 answer waits only for an open-claim slot.
