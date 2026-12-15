claim: python-decompress-shrink-behind
by: claude-code
outcome: partial
evidence: docs/notebook/2026-12-15-python-handover-parallel-fill/; build/python-handover-parallel-fill d0632ff4; build/python-decompress-shrink-behind-v1 5c094448

**What was asked:** under the owner's overnight preference 2 (#3389), make `mibz2.decompress()` stop holding its output twice, inside the unchanged abi3-py310 wheel.
**What I found:** I registered this claim (#3395) and implemented an uninitialised Limited-API `bytes`, filled tail-first while the decoded `Vec` shrinks behind it. I then found that two other sessions had reached the same mechanism minutes earlier: #3390 admitted it as `python-zero-extra-copy`'s `python-uninit-bytes-handover`, #3394 implemented it, and #3396 reviewed and replicated it. My version passed this claim's frozen stop test against master: Wikidata peak RSS 437 → 269 MiB at t1 and 480 → 306 MiB at t4, and wall 0.752 at t4. One part is distinct and not in #3394: filling each step with up to 4 copiers. On #3394's head that cut `decompress` wall from 302.6 to 244.0 ms at t4 (0.800 [0.792, 0.879]) and by 9% at t2, at +4% CPU, with peak RSS unchanged.
**What changed:** the card is narrowed to the parallel fill (mechanism `python-handover-parallel-fill`, paths `src/handover.rs` and `src/python.rs`). The handover itself is left to `python-zero-extra-copy`. The VM evidence is in this PR. Both implementations are preserved on origin.
**What's next:** when #3394 merges and `python-zero-extra-copy`'s hold is released, claim this, rebase `build/python-handover-parallel-fill` onto the merged head, and rerun the narrowed rule's A/B against it. B5's independent review of the copier change is required before merge. Then carry the result into the next release.
**Caveats:** these are VM figures (4 vCPU) and make no i9 claim. `readall()` still fills with one copier, because `Reader` does not keep its thread count.
**Utility:** 2. It delivers a measured 20% wall gain on Python whole-output decoding at 4 threads, stacked on #3394's memory gain, at little cost. Part of the session went on a duplicate.
