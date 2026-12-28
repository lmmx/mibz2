claim: decoder-composition--idle-smt-finish
by: claude-code
outcome: partial
evidence: PR #4113 at eb7434d3c75812a50b8556255805a9b3b1931217; frontier/deltas/2026-12-27-direct-lifecycle-readback.md

# Louis parks the shared-thread change (#4113)

On 28 December 2026 Louis answered the readback's open question: "park #4113 with its mixed result preserved". So neither the repair, the closure nor production as it stands. #4113 stays open as a draft, unmerged, at the head that ran.

**What is kept.** The readback: on Wikidata x4 the change takes 0.984 of master's time, on 3,532 distinct blocks 1.016, and `pattern` needs 1.110 of its peak memory. The patches, rules and scorer are on #4113's branch.

**What a revival would try first.** `life.patch` plans 16 blocks ahead where master allows 40 at ten workers, the likely cause of the distinct-block loss. A three-line change that restores master's limit is in #4113's description. In a container it decodes five files to master's bytes and passes the direct route's 35 tests. Its speed is unmeasured, the distinct blocks were not run there, and `pattern`'s 11% did not reproduce, so it is not known to fix either loss.

**Not to be done without a new decision from Louis:** that repair, a repeat of `bench-direct-lifecycle-i9`, or any run of `bench-idle-smt-finish-i9` (twenty threads, never approved). Neither recipe is in the queue.

incidents: none
