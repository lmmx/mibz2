claim: segmented-u24-i9-transfer
by: codex
outcome: partial
evidence: #2409; source c3e4b65ed1cccba3ecba34ef5eb9b8479f2582fd; docs/journal/2026-12-03-segmented-u24-transfer/registration.md

**Physical wall-time benefit remains unknown.** Implemented the scoped #2378 E2_l2_u24
versus matched E1_l2_u32 screen at 1/4/8/10/12T on Wikidata x4/text, guards at 1/8T,
with shipped API context and identical-u32 A/A control. All arms pay full decoding;
every output gets libbzip2 SHA-256 parity. Root/research decoder sources are unchanged.
The same-binary geometric-mean paired intervals reuse `mtf_fold.paired_ratio_ci`.
The 25-minute hard attempt cap includes preparation and creates one standard bundle.

**Validation:** nine analysis regression tests; driver release build, rustfmt and clippy
clean on pinned Rust 1.99.1; existing release library suite 3/3 (boundary, multicycle,
real/adversarial/malformed parity). Full 1.99.1 recipe smoke at 1/4T passes (32 complete
output checks, 24 timed rows), including logging restoration and bundling. CI-equivalent
pre-commit passes locally. The earlier 1.90.0 smoke attempts are also archived:
first applied physical A/A gate and was VOID due to VM noise; revised smoke explicitly
skips that gate and remains SMOKE, never performance evidence. Physical gate unchanged.

**Decision:** this diagnostic can justify a narrow u24 Segmented port, not replacement
of the research pipeline into production. Preserve historical guards and report every
shipped contrast; Open routing differences make shipped Wikidata comparison noncausal.
A matched primary wall regression vetoes a port; no minimum-effect adoption hurdle added.

**Next:** focused independent pre-data review, exact-head applicable checks, then existing
ready signal and separately acquired queue ownership. Current queue reservation is respected.
Verify the returned bundle digest and exact pin before recording wall readback/disposition.
The run has not been signalled, queued or measured on the physical machine.

**Handoff:** #2415; continuation `segmented-u24-i9-transfer--review-screen-final`
will carry the final full head; superseded earlier pins grant no execution authority.

**Incidents:** persisted `swarm/incidents/2026-12-03T002543Z-1937ab.md` (corrected
continuation transcription; wrong pin never used).
**Utility:** 2 | executable bounded transfer test for an existing promising representation;
physical result and disposition remain an explicit obligation.
