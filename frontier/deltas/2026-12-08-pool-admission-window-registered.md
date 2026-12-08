claim: decoder-composition--pool-admission-window
by: claude-code
outcome: partial
evidence: research/composition-probes/pool-admission-window/README.md on research/pool-admission-window at e2791500 (frozen before any timing); 8 scorer tests; an outside exactness check of decode_pooled_window (32 cases: 1, 2, 4 and 9 workers, windows 1 to 72, text exact and production's error on a truncated stream); VM smoke of the whole recipe (smoke corpus, no perf)

**What was asked:** lead 0's sole next action (owner, 8 December 09:37Z): diagnose the pool's extra post-Huffman work and traffic before any further intervention, corrected before freezing (Dot, 09:34Z) so that memory-controller bytes are never assigned to a phase.
**What I found:** nothing timed yet.
**What changed:** research branch research/pool-admission-window, built on pool8's 7e477d58: the pool's window as a parameter in the research copy of src/pooled.rs (the default unchanged at four a worker; the library test now covers windows 1, one a worker, four and eight a worker), a nine-arm child (windows 9, 18, 36 and 72 at nine workers, untraced and traced, the traced arms recording delivered block sizes; the stream decoder untraced for context), scorer, tests and the recipe bench-pool-admission-window; this queue row.
**What's next:** ready-tag at a pin where Test and Miri have passed; read back against the frozen rule; name the operation a new algorithm could remove, its cost and the paired test that would price it, or the comparison that would separate concurrency from waiting if this does not.
**Caveats:** the windows may change concurrency as well as waiting; the rule measures that rather than assuming it, and says UNSEPARATED when no window holds concurrency while varying waiting. The stream arm is context only.
