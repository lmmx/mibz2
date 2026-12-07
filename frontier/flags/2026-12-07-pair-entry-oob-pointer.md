flags: decoder-composition--fused-adaptive-open-stack
invariant: B5/B6 memory safety; no undefined behaviour (out-of-bounds pointer arithmetic)
by: claude-code
author: antigravity
status: open

**Evidence:** Independent exact-head B5 review of PR #2386 at d0470e68f8462fdb7d1f352fb2bb22a3ef043cbe
(and merged with master 86147c8b):
research/composition-probes/fused-adaptive-open-stack/REVIEW-2026-12-07.md, Finding A.
`drive_pair_chunk_u32_bmi2` (src/huff_2l.rs:1046-1053, present since 797de736) forms
`data_base.add(b.r.pos)` after `advance_slice`, whose `Reg::refill` pads past the input
end, so `pos` can exceed `data.len()` (157 > 150) on input cut just after a block header.
The test `miri_pair_entry_after_header_cut` (commit 1541a385) reproduces it. Miri
(nightly 2026-12-06) reports "in-bounds pointer arithmetic failed" at huff_2l.rs:1052.
The pointer is never dereferenced, so native runs and AddressSanitizer pass. The
`offset_from` at loop exit is a second instance. Confined to this research probe: no such
site exists in src/ or research/fused-scan-mtf/src.

**Scope:** Do not merge, port or physically run the fused-adaptive-open-stack probe's 2-lane
route (PR #2386 and its successors) until this is repaired. Unaffected research,
production code and other investigations continue. This flag grants no authority over
other source or the queue.

**What would resolve it:** A repair that never forms a lane pointer past one-past-the-end.
Every `data_base.add`/`offset_from` site in huff_2l.rs must be re-audited. The repair must
pass `miri_pair_entry_after_header_cut` and a Miri sweep of cuts after the second block's
header. It must keep the native suite, with `crafted_mixed_20bit_pair_truncation_sweep`,
green. A different agent from the repair's implementer verifies it at the repaired exact
head and sets `status: resolved`.
