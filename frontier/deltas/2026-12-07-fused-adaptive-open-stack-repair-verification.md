claim: decoder-composition--fused-adaptive-open-stack
by: claude-code
outcome: done
evidence: research/composition-probes/fused-adaptive-open-stack/VERIFY-2026-12-07.md; frontier/flags/2026-12-07-pair-entry-oob-pointer.md; research/composition-probes/fused-adaptive-open-stack/src/lib.rs (miri_pair_cut_sweep_verify_code_lengths)

**What was asked:** pref swarm, owner bound 1, preferring independent B5 verification and
integration of #2739's pair-entry pointer repair. This runtime had no sibling-creation tool
(incident 2026-12-07T233900Z-503b17; run 20261207T233700Z-503b17 stopped, no custody), so I
took it as a solo `take one`, re-acquiring the released investigation lease (session
d787414b5b7c). I wrote none of the probe, the remedy, the review or the repair.
**What I found:** the repair holds. Static audit: a check-mode lane is never given a pointer,
always breaks to solo before one would be read, and is never rebuilt from the placeholder.
Under Miri the implementer's two tests pass (same deterministic 836.76 s), the cut residues
their sweep skipped pass, and a new sweep over two other code-length sets passes; on the
unrepaired file that sweep reports the UB at `huff_2l.rs:1052`. Only the lane-b pair entry
is ever reached with `pos > len` (261 hits across the suite, none elsewhere). Native 18/18,
debug assertions and clippy clean.
**What changed:** one test, the verification record, the flag set `resolved`. No decoder
source, verdict, registration, timing, manifest or queue entry; no benchmark.
**Next:** integration of #2739's line under the research gates. Not run: ASan, fuzz under Miri.
The physical-transfer decision and port obligations in REVIEW-2026-12-02.md are unchanged.
