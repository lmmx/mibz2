claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: research/composition-probes/oracle-crossing-composition/nocopy/README.md (frozen before any timing); 11 scorer tests; VM smoke exactness (three arms libbzip2-identical, SCMa0 copying 0 B)

**What was asked:** the composition run's supplied-codes arm paid a 425 MB scratch copy its walk never reads (found in the journal review of #2650). Price that copy and ask again whether codes and order help ideal MTF/RLE2 without it.
**What I found:** nothing timed yet, by design. Skipping the copy needs one research-only switch; allocation, growth and zero-fill stay as they were, and arms that chase links still copy.
**What changed:** `crossing::set_skip_unread_copy` and its use at the copy site (feature ideal-crossing only); a child, runner and scorer under the investigation's nocopy/ directory with arms SCM, SCMa and SCMa0; memory-controller bytes around the timed decode with per-child idle correction; recipe bench-oracle-crossing-nocopy.
**What's next:** queue row, ready tag, readback under the frozen rule.
**Caveats:** an oracle result is not a decoder result. Bytes are unmeasured, not void, if the i9's perf cannot count the memory controller system-wide. Per-worker finish times are not in this run.
