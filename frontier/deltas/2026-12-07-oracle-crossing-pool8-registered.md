claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: research/composition-probes/oracle-crossing-composition/pool8/README.md on research/oracle-crossing-pool8 at 9e60440a, re-pinned to 7e477d58 with formatting only (frozen before any timing); 5 scorer tests; VM smoke

**What was asked:** one change paired against the pool: eight pool workers instead of nine, the delivering thread unchanged; the verdict on untraced wall and memory-controller bytes, traced pairs for explanation only (owner, 09:49).
**What I found:** nothing timed yet; the VM smoke is exact.
**What changed:** research branch research/oracle-crossing-pool8 (root crate unchanged from ba6faa7d): a four-arm child, scorer, tests, recipe; this queue row.
**What's next:** first ready-tagged at 9e60440a before CI; re-pinned (formatting only: Cargo.toml key order as master's, rustfmt on src/pooled.rs) to 7e477d58, where Test and Miri both passed before the ready tag moved there (10:38). The run is ready at 7e477d58 behind the release's scaling run.
**Caveats:** eight workers also hold 32 blocks in flight rather than 36 (the window is four a worker): part of the one change in this design.
