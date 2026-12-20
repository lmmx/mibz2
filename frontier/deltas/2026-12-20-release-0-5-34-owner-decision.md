claim: release-0-5-34
by: claude-code
outcome: partial
evidence: [owner decision](../../docs/journal/decisions.md)

# 0.5.34: the owner's conditional approval, and the version question

Louis answered the release request on 20 December 2026 (recorded verbatim in docs/journal/decisions.md). Publication from candidate_pin 7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b is approved once the §3.5 preflight against v0.5.33 and an extra paired i9 run pass. That run compares each public decode API separately: decode_parallel on Wikidata x1 and x4 at 10 threads, the in-memory reader, the streaming reader, and an end-to-end file-to-file decode, with breadth corpora. The old `needs_louis` is cleared; its measured component numbers stay in this card's history at 64de3ae6.

The candidate adds public API against v0.5.33: `BlockGuard` and `StreamDecoder::next_block` (#3711), `Kernels::neon` and `Kernels::pmull` (#3397), and new Cargo features, `par-fused` among them, now a default. So the choice between 0.5.34 (patch) and 0.6.0 (minor) is the owner's, on `release-0-5-34-version`, with the Cargo 0.x consequence stated there. The recommendation is 0.5.34. Every other §3 gate proceeds meanwhile.

Next: acquire `release-0-5-34`; then the §5c sweep, the paired CI benchmark, the feature review, the preflight row and the paired per-API recipe, all queued behind `bench-retained-rank-breadth-i9`.
