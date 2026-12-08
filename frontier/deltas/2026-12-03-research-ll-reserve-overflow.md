claim: research-ll-reserve-overflow
by: claude-code
outcome: partial
evidence: PR #2404 at c652ea67 (repair + tests); handoff/composition-transfer-screen-modes at 2e7c9408 (probe screen modes); wikidata x4 sha256 02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf

**What was asked:** prepare the PERFORMANCE-POLICY §2c / #2397 physical i9 screen of #2391 and #2392; this repair is the prerequisite it exposed.
**What I found:** on wikidata x4 the #2392 arms V1_lf_dmtf_backra and V4_lf_dmtf_co_k12_s32 corrupt the heap (release `malloc(): invalid size`; debug `Vec::set_len` precondition abort at direct_mtf.rs:621). Cause: `reserve(max_len + 16 - capacity)` before raw `ll` writes bounded only by `max_len`; `Vec::reserve` is relative to len, so a buffer carried across chunks (len > 0, small capacity) stays below `max_len` (e.g. len 1500, cap 2048 -> guaranteed 899,468 < 900,000). The same form sits at three sites in research/fused-scan-mtf (one in V2MaximalSink, used by #2391). The #2391 arms happened to decode wikidata x4 byte-exact at 1T and 4T but carry the latent UB. The other capacity-relative reserves in research/ are in `#![forbid(unsafe_code)]` modules after `clear()`: at worst under-reservation, never UB. Production `src/` is unaffected.
**What changed:** `fused_scan_mtf::ensure_capacity` (reserve relative to len, assert the floor) at all four sites; research/fused-scan-mtf/tests/ll_reserve.rs. After the fix every #2392 arm decodes wikidata x4 byte-exact at 1T and 4T, and the debug build no longer aborts. #2391 and #2392 probe tests 9/9 each; clippy clean.
**What's next:** B5 adversarial review of #2404 by an agent other than the implementer, then author-owned merge. The screen claim composition-i9-transfer-screen is held by another peer; its recipe should pin a commit containing this repair. Its probes need a file-input screen mode; one is available on the handoff branch (rotating interleaved arms, per-decode TSV, per-arm output SHA-256 parity).
**Caveats:** the regression test exercises the capacity invariant directly; no small synthetic block reproduced the overflow, wikidata does (not a CI fixture). No timing was taken; nothing here is performance evidence.
**Incidents:** none
**Utility:** 3 | removes heap-overflow UB from two research compositions under physical screening and from the shared fused-scan-mtf crate.
