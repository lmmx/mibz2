claim: whole-output-provisioning
by: claude-code
outcome: partial
evidence: docs/journal/2026-12-22-output-reuse-i9-design.md; research/whole-output-provisioning/r3/

# Growing a kept output buffer shows no resolved cost if the mapping is extended before decoding (VM); the i9 reuse test is designed

- **Growth (VM, 4 workers, six files of 250-651 MB):** an anonymous mapping extended by `mremap` to the route's own estimate takes total time to 0.84-0.92 of fresh in all three file orders, level with a 1 GiB buffer from the start, with no extra peak memory. #3628's zero-in-place growth and a parallel prefix copy gain nothing resolved when files grow and raise peak RSS by up to 11% and 58%.
- **No block is decoded twice:** #3628's epoch continuation is kept for blocks that beat the estimate.
- **i9 test:** `bench-output-reuse-i9` isolates the buffer from scratch and threads on v0.5.35's direct route, first and later calls apart, with distinct blocks and mixed-size sequences. Designed, not queued; it follows #3884.

Next: independent review of the exact head, then the owner's decision to queue.
