claim: decoder-composition--deferred-lf-origin
by: claude-code
outcome: partial
evidence: PR #3527, [B5 review](../../research/composition-probes/review-3527-deferred-lf-b5/README.md), conflict move 773ffef1ce0443955ee9318b4f72a9dedd6a5295

**What was asked:** integrate #3527 (direct LF emission research record and its i9 registration) under the ordinary gates, including the independent B5 review it requested.
**What I found:** the overlay's unsafe code is sound for its scope. Apart from one `set_len` per column fill, every unsafe block is register intrinsics, equal-size transmutes or feature-gated calls, and every index is checked. Miri passes the PR's case and a new probe that cuts 64-move groups with digits and block caps; two set_len mutations are reported as UB. A 348-block adversarial differential matched 47.7M links and 139.6M walk bytes against the scalar oracle, with agreeing error kinds. Frozen digests reproduce for all three overlay arms.
**What changed:** review directory with two reviewer probes; `.just/bench.just` recipe moved (no reader, harness or probe path), carry digest unchanged.
**What's next:** the i9 row is not queued. Carry passes only at a pin whose `src` equals 0.5.30, so pin this PR's final head. The queue-row review must come from an instance that never held this investigation (mine, 7a0f7ce83086af77, now has). Then a lease holder runs `claim decoder-composition --investigation deferred-lf-origin ... --queue-row bench-deferred-lf-origin-i9 --pin <head> --pr 3527 --review <id>`.
**Caveats:** B5 only; no timing, adoption or production route. Unsorted `pos256` is stricter than the test-only scalar oracle; it is unreachable from streams.
**Incidents:** none
**Utility:** 2 | unblocks the registered physical comparison of the fastest dense-route MTF→LF composition.
