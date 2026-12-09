claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: research/composition-probes/oracle-crossing-composition/lend/README.md (frozen before any timing); 7 scorer tests; VM smoke exactness and reader-copy counts

**What was asked:** every crossing child consumed through Read, so the in-order reader copied all 839 MB out; BzReader already lends blocks through BufRead::fill_buf. How much of the real-MTF crossing's 1.1 ms margin does the copy-out cost?
**What I found:** nothing timed yet. No decoder or API change is needed: the lending path is public.
**What changed:** child, runner, scorer and tests under lend/ (arms SCa0, SCa0L, SCMa0, SCMa0L; both consumers fold every byte); recipe bench-oracle-crossing-lend. Root crate identical to c0c818ef.
**What's next:** queue row, ready tag, readback; a crossing here is "through the block API", not a Read result.
**Caveats:** oracle screen with scanning, construction and codes and order ideal; the copying arms' consumer now reads every byte, so their medians are not those of the earlier sink-consuming runs.
