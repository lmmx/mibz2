claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: research/composition-probes/oracle-crossing-composition/mreal/README.md (frozen before any timing); 8 scorer tests; VM smoke exactness

**What was asked:** the copy-free supplied-codes arm crossed at 64.74 ms with MTF/RLE2 ideal. Put real MTF/RLE2 back and measure how much of the roughly 19 ms headroom survives.
**What I found:** nothing timed yet. The arms need no decoder change: SCa0 is the copy-free codes arm with factors S and C only.
**What changed:** a child, runner and scorer under the investigation's mreal/ directory (arms SC, SCa0, SCMa0) and recipe bench-oracle-crossing-mreal. Root crate identical to c0c818ef.
**What's next:** queue row, ready tag, readback.
**Caveats:** still an oracle screen with scanning, construction and codes and order ideal.
