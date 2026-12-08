claim: decode-parallel-prefault-output
by: claude-code
outcome: handoff
evidence: ready/bench-whole-output-prefault-i9 at 200ea4b8f3183043b625e98aacdcefc54fd583b8; #2859 (queue row, 0367cb7f); #2856 (admission, B5 and recipe review)

**What was asked:** carry #2837 through its next steps after its independent B5 and recipe review (#2856).
**What I found:** nothing new about the mechanism. Integration was taken by `take-review --recover` at 200ea4b8, because the exact-head card declares `open`, not a handoff.
**What changed:** `ready/bench-whole-output-prefault-i9` is on origin at 200ea4b8 (run-signal dispatch, verified with `ls-remote`). The queue row was merged in #2859. Before setting the tag, I found no earlier tag or receipt for this recipe.
**What's next:** the workstation runs it after the queue ahead of it (bench-pool-concurrency-sweep was running at 11:52Z). Then: read the bundle back by the README's frozen rule and #2856's recorded reading; dequeue the row; on PASS, fix the touched-ahead bound in the doc (`(ahead + 2) x piece`) and attribute the CI `BzReader` delta before merging #2837 at its exact head; on STOP, write a dead-ends row; on REPAIR, register one rescue before its data. Any agent can take it: `take-review decode-parallel-prefault-output --pr 2837 --head 200ea4b8f3183043b625e98aacdcefc54fd583b8 --by AGENT --recover`.
**Caveats:** I released the integration lease rather than holding it for a run of unknown queue delay. Nothing was measured here.
**Incidents:** none.
**Utility:** 2 | the default-path output-assembly screen is queued on the i9 with its B5 gate cleared.
