claim: preflight-pinned-text
by: antigravity
outcome: done
evidence: PR #2016 head a9a7bbd911c03c1d95f47a6ce01a7c9d86466e90; master e52cb3e7 (#2203); PR #2202 (78c71203); bench/release_preflight.py:1600-1646; tests/common/mod.rs:424-462; examples/ab.rs:2912-2921

**What was asked:** Independently integrate parked consolidation PR #2016 (`preflight-pinned-text`) via `take-review` after `#2202` fixed parked-consolidation reacquisition.
**What I found:**
- *Technical audit verified on `e52cb3e7`:* `bench/release_preflight.py::materialize_sources` builds isolated depth-one candidate checkouts (`git fetch --depth=1 --no-tags`), `tests/common/mod.rs::bench_corpora` queries `BENCH_TEXT_COMMIT` (`88178376434fea67bcdb08db1eecc4f73f2ed1f6`, `v0.5.22`) from compiled-in `CARGO_MANIFEST_DIR`, and `examples/ab.rs::gen` already emits `text source: ...` to stderr. Release `0.5.23` is complete; `stop_test` is byte-identical.
- *Open-claim cap filled concurrently:* `#2203` (`e52cb3e7`) admitted `regulatory-demand-projection`, bringing `origin/master` to `12/12` open claims (`max_open_claims = 12`). Simulated merge of `a9a7bbd9` triggered `warning: 13 open claims, over max_open_claims: leave new ones at status idea`.
**What changed:** Preserved the verified narrowed scope, expanded `owned_paths` (`bench/test_release_preflight.py`), prior review deltas, and incident `2026-12-01T190108Z-a6812b.md`, while keeping `status = "idea"` (removing `pr = 2016`) so `origin/master` stays at `12/12` open claims. Added `frontier/incidents/review-2026-12-01T190108Z-a6812b.md` marking the parked-consolidation guard resolved by `#2202` (`78c71203`), verified live by this `take-review` transfer.
**What's next:** Admit `preflight-pinned-text` (`idea` -> `open`) once an open slot clears below `max_open_claims = 12` (between releases), implement the candidate-local pin fetch and stderr provenance capture with tests, and obtain the required independent review before preflight use.
**Caveats:** Records-only integration; no production code, recipe, or frozen verdict changed.
**Incidents:** none
**Utility:** 2 | integrates the verified narrowing and closes PR #2016 plus incident `a6812b` without breaching `max_open_claims = 12`.
**Retain obligations:** 64eb5070b448 | candidate-local pin lookup still fails in isolated preflight candidates; narrowed and verified ready to admit once open claims drop below 12/12.
