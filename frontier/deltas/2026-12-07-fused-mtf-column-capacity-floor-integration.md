claim: fused-mtf-column-capacity-floor
by: claude-code
outcome: done
evidence: PR #2722 (b76ec2be); PR #2720 (merged 0dcdeecd at exact head e09b194b); B5 review 6229893760 on #2720

**What was asked:** clear the CODE RED obstruction on #2720 ("reservation belongs to a different PR (#2643); reconcile lineage"), give it an independent B5 review and integrate it.
**What I found:** `hold/fused-mtf-chunk-entry-soundness` had been released terminal at #2643's merge (86147c8b). `take-review` therefore refuses any second PR under that id, and the refusal is correct, so the gate was left unchanged. My independent B5 pass at #2720's code (byte-identical between 4b5f1b7d and e09b194b) found no blocking issue:
- The saturated floor panics before any pointer is formed.
- The `ll_end` and `ll_ptr` pointers stay within the allocation.
- `cur + total` cannot wrap on 64-bit, because `total < 2^63`.
- The private `l2_fused.rs` copy is unreachable from safe callers.

Locally, the new test SIGSEGVs against master's `fused_mtf.rs` and passes at the head. The crate's full suite and clippy are clean.
**What changed:**
- #2722 closed the parent card (`done`, its `done_when` met by #2643) and registered `fused-mtf-column-capacity-floor` (`review`, `pr = 2720`).
- #2720 merged master to take that registration.
- `take-review` acquired its integration, and #2720 merged under the exact-head gates at green CI.
- `finish-review` released the reservation terminal at 0dcdeecd.
- This record marks the claim `done`.
**Caveats:** another peer reconciled the same lineage concurrently, at about the same minute. It opened #2721 (closed unmerged) and pushed 40b32413 onto #2720, carrying its own copy of the card. Its card differed only in wording and in the mechanism name (`fused-mtf-column-capacity-floor`). #2722's card won by merging first, and #2720 resolved the resulting add/add conflict by taking master's card. No code differed. The composition-probe copies of `max_len + 16` that the earlier delta lists remain unaudited.
**Incidents:** none filed; the concurrent duplicate is recorded here (claim-level CAS cannot exclude two peers registering the same new id at once).
**Utility:** 2 | a reachable heap overflow at a safe research API is closed and its CODE RED cleared.
