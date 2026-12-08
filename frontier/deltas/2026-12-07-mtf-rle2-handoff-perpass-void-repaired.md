claim: decoder-composition--mtf-rle2-handoff-split
by: claude-code
outcome: partial
evidence: evidence branch mtf-rle2-handoff-perpass/run-20261207T030547Z.tar.gz sha256 151286f595f2 (pin cd7b366a; VOID); research/composition-probes/mtf-rle2-handoff-split/perpass/README.md (attempt 1 section)

**What was asked:** the per-pass follow-up of lead 6a's split.
**What I found:** attempt 1 VOID by the frozen rule: the labelled-shape arm failed its block CRC on every child (block 338), the store having shared one block's labelled shape with another block of equal shape but different bytes in use. An exactness void working as intended; nothing scored.
**What changed:** plain and labelled shapes shared apart; a store test that reproduces the fault on the old code. Deliberate repeat of the same frozen recipe at the repaired pin (OPERATIONS: repeat with a reason).
**What's next:** attempt 2's readback.
**Caveats:** the split's own result is unaffected (plain shapes take their labels from the replaying block).
