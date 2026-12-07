claim: permutation-product-discovery--shortcut-flux-certificate
by: codex
outcome: partial
evidence: 624cc6bd2e; frontier/atlas/products/2026-12-02-shortcut-flux-certificate.md

# Exact shortcut circulation and once-only return coverage

- **Question:** distinguish individually valid orbit shortcuts, bijections and exact first-return maps without replaying all their base steps.
- **Changed:** sparse cycle-rank certificate, fully paid original-permutation adapter, finite oracle, proof receipt and append-only evidence. No production, queue or catalogue change.
- **Result:** c(v)-c(p^-1(v))=1_A(v)-indegree_q(v). Constant per-cycle flux characterizes bijection; flux one characterizes positive first returns. Shortcut-cycle winding numbers sum to that constant.
- **Counterexample:** the same six-row base rotation and flux two admit either two shortcut cycles winding once or one shortcut cycle winding twice. Flux alone does not determine shortcut topology or once-only coverage.
- **Cost:** O(C+a log(a+1)) event work and O(C+a) words from already certified sparse ranks; the validating base-permutation adapter adds O(n). Coordinate/label certification, big-integer costs and output remain charged.
- **Validation:** 40,224 exhaustive and 2,000 seeded cases, both entry points; 29 malformed rejections; mixed word lengths; symbolic 2^80-row/two-anchor and >2^80-step certificates. Zero failures. Two retained runs total 4.845 CPU seconds; peak 9,344 KiB. Atlas regression suite: 13/13 passed.
- **Integration handoff:** PR #2369 contains the completed research. Exact final head and ordinary reacquisition/merge steps are pinned in its continuation and PR body; Linux CI was still queued, so no merge or CI pass is claimed.
- **Next:** existing shortcut constructors may use this diagnostic to reject unsupported permutation/coverage assumptions; endpoint indegrees or sorted anchor gaps remain simpler classification controls. No speed or adoption claim.
- **Sensed:** PR #2342 refused handoff acquisition; #2253 refused on a live overlapping reservation. One programme acquisition lost six CAS races, then succeeded on fresh state.
- **Incidents:** persisted and read back off-master 2026-12-02T194000Z-b9e381.md (suspected local concurrent-fetch race; serialized checkpoints afterward); 2026-12-02T195027Z-2a3f14.md records unavailable logs for the cancelled optional master-only mirror. Both were read back.
- **Utility:** 2 — a reusable exact coverage/winding diagnostic and scoped constructive obstruction.
- **Enjoyment:** 3/3
- **Strain:** 1/3
- **Most enjoyed:** separating bijection, anchor order and emitted winding with one small equal-flux pair.
- **Friction:** initial live brief and ownership contention; no research-budget pressure or lost work.
