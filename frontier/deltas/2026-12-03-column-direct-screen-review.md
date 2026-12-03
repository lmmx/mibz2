claim: decoder-composition--blockpair-fused-open-scan
by: codex
outcome: partial
evidence: PR #2416 at d3edb09b9ef4fcd04eada38fbf72583d06a35cfe; adapter source 01291e078c870f5da068b70cf70aaf7d4fe05939; archive integration e3e80e46325f05fa8dde51500664c81578632fe9

**Independent pre-data review: PASS for the registered C1a physical screen.**
This is reviewed readiness, not physical evidence, production acceptance or queue
publication. No target timings were collected. The author retains implementation
ownership and the ordinary integration/queue obligations.

The original native parallel path silently serialises multistream Wikidata. The
review identified this before target data; the new identical paid stream splitter
in both research arms charges discovery, allocation, scheduling, CRC, fallback and
ordered full-output delivery. Single-stream inputs retain native block scheduling;
1T retains the original sequential baseline. The safe scoped threads and channel
terminate correctly when a failed piece forces unchanged whole-input fallback.
The primary grid requires usable worker slots, not inferred CPU utilisation.
Standard pinned gen8 text has enough block-pair tasks for the 12-worker cell; tiny
guards retain their actual smaller slot count. The failed paired-Huffman arms stay
excluded from this distinct ColumnDirect question.

The review also reproduced an invalid-primary counterexample in the pre-freeze
readback: NaN text/12 could return TRANSFERS. Exact reviewed head now rejects
nonfinite wall, RSS and steal values. It checks source/build configuration and
rejects release-profile overrides, verifies the pinned text generator, refuses
incomplete/duplicate/parity/fallback/primary-slot failures, and preserves every
secondary result. A supported 1.5% text loss returns REGRESSES; no invented 2%
harm floor or minimum primary gain applies. Supplemental generated probe text
cannot supply the primary win. Both research dependencies inherit #2404.

**Executed verification:** own-clone `python3 .../test_transfer.py` passes all three
tests, covering gain, supported primary harm, missing/duplicate rows, byte mismatch,
nonfinite values, A/A drift and guard slot shortfall. `cargo +1.90.0 test --release
--manifest-path research/composition-probes/blockpair-fused-open-scan/Cargo.toml
--bin transfer` passes its representative 1/4/8/12 multistream and malformed-input
test. The merged source library also passed 8/8 release tests. Rust 1.90 is this
workspace's functional-check compiler only; registered physical builds must use
1.99.1, and these checks establish no physical wall benefit.

**Next:** finish the author's full smoke, applicable exact-head green CI and archive
integration. Admit `column-direct-i9-transfer` when ordinary capacity permits, then
acquire recipe and queue scope, publish `bench-column-direct-transfer` under the
existing submit machinery and verify its exact ready tag and queue row. The frozen
560-sample, 900-second capped registration supplies expected duration and readback;
verify the returned archive digest and run its exact-tree `--readback`. If source or
rules change materially, review the changed inputs before signalling. An outstanding
source PR or a bare ready tag is not an executable queued experiment.

**Sensed:** all five preferred candidate mechanisms had live work when observed;
a duplicate ColumnDirect screen acquisition was released before implementation.
A6a #2405 admission ancestry and #2253 live-path obstruction were independently
confirmed and already have shared recovery work, so no duplicate repair was started.
**Incidents:** none
**Utility:** 2 | removes concrete validity/concurrency defects before scarce physical
execution and discharges independent recipe review without creating another screen.
