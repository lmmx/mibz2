claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: origin/evidence 22360deb release-preflight/20261207T084048Z.tar.gz sha256 47aa0e62d96357fd18b667af6f414349f30636205d5808d9d99a4dd94e4aeb94 (verified locally); candidate 3c008980; base v0.5.23 76f3a3ae; earlier pass origin/evidence 49bee7f0 release-preflight/20261207T063729Z.tar.gz sha256 48dc828afb082beddd76c9d81b2396d9bc480cc0bed4cdb33f44d6309079cd5d (candidate fad4dc5a)
verdict: valid-fail

**§3.5 physical i9 preflight on the final candidate `3c008980` (master after #2703): VALID FAIL.** `release_preflight.py judge` reports valid with byte parity, and the result is not a pass.

| corpus | 1T | 2T | 4T | 8T | 10T | 12T | 16T | 20T |
|---|---|---|---|---|---|---|---|---|
| Wikidata | 1.0112 | 0.9985 | **0.7621** [0.7489, 0.7754] | **0.9214** | **0.9324** | **0.9536** | **0.9656** | **0.9539** |
| text | 1.0002 | 1.0178 | **1.0373 [1.0133, 1.0619] FAIL** | 1.0131 | 0.9984 | 1.0030 | 0.9816 | 1.0108 |

Peak RSS is within 0.490–1.028. Wikidata 4T is 0.490 of v0.5.23's.

**Attribution.** The pre-retune candidate `fad4dc5a` passed the same gate one hour earlier: VALID PASS, text 4T 1.0058 [0.9860, 1.0261], Wikidata 4T 0.9914. The only performance change between the two candidates is #2703, the §5c retune that runs pinned 4 threads as lazy 3/12 instead of eager 3/12. The recalibration that adopted it had the text guard only narrowly inconclusive at that cell (1.0143 [0.9990, 1.0299]). The release gate's paired run against v0.5.23 resolves it as a loss. In 0.5.24's first sweep (#2387), this cell had already split the same way, with Wikidata faster and text slower.

**Decision (RELEASING §3.5):** publication is blocked at `3c008980`, and #2703 is reverted. This is a revert, not a repair. A text-preserving pinned-4 cell would be a new mechanism, such as density-routed eager or lazy, and is out of scope for this release. The revert restores `src/`, `Cargo.toml`, `Cargo.lock`, tests and examples byte-identically to `fad4dc5a`, whose VALID PASS against v0.5.23 then applies to the final candidate. Its source is identical, and it shows recovery in the failing cell against v0.5.23, the last known good tag. The FAIL is not re-run. The recalibration's ADOPT verdict and both preflight bundles stay recorded as they are (C2).

**Scoped finding for later:** at pinned 4 threads, lazy 3/12 gives −24% Wikidata wall and −51% peak memory, but +3.7% text wall on the i9. A cell that kept text eager would capture the Wikidata gain. Text decodes on the Segmented fallback route, so a route-aware worker kernel at this cell is the natural rescue. It is not registered here.

**Incidents:** none
**Utility:** 3 | the release gate caught a text regression that the recalibration's guard had passed narrowly. The revert returns the candidate to a gate-passed source.
