claim: release-settle-and-chain
by: claude-code
outcome: partial
evidence: examples/ab.rs (bench 3.10.0), bench/settle_policy.py, bench/settle_zero.py, bench/release_chain.py, docs/journal/2026-12-17-settle-zero-registration.md

**What was asked:** remove the 2 s settle that dominates release i9 time, test settle 0 against 2 first, and chain sweep to preflight to release automatically; leave 0.5.33 untouched and merge nothing before its tag.
**What I found:** the settle was two things at once: the busy-process check and its idle sample. In the 0.5.33 sweep, settle-2 runs logged a median 0.04 cores of other load before and 0.1 during runs, so the sample guarded against nothing it could not see from the runs themselves. Locally, 12 runs took 3.4 s at settle 0 against 25.3 s at settle 2; a competing three-core load was caught after one run and waited out, as before.
**What changed:** `ab run --settle 0` reads the others from the invocation's latest 2 s of runs and the runnable count, sampling 2 s only before the first run or when busy; `--settle-at T=S` pauses per thread count; `gate` in each record. `bench/settle_policy.json` (still settle 2) feeds the preflight, screen/whole-output, release-scaling and in-memory recipes, and is required of every sweep after 0533; it is passed only to an ab with the gate, so 0.5.33's own harness runs as before. `bench-settle-zero` and its frozen rule. `bench/release_chain.py` with run-signal.yml's `release-chain` job, `bench/release-chain.toml` (unarmed), RELEASING §3.6 and §5.5.
**Independent review (RULES O2):** one focused round by a different agent at f73b33de (reviews 6398945049, benchmark; 6398951409, chain). Its findings and my decisions, applied in place (the review allowed this instead of an A/B split):
- B1 (accepted): an unpinned or full-width run attributes no CPU, so a sustained one-core competitor passed the window (1.04-1.12 cores, never sampled) where the 2 s sample waits. The window now counts the others no CPU accounts for as one CPU's (generalised from the review's `each.is_empty()` to the run's own CPUs at any width). Reproduced and fixed: the same competitor now triggers a sample and the old wait. Detection takes about 1 s of the competitor's runs, the 2 s average's own sensitivity, as the sample had; each run's `others_busy` stays in its record.
- B2 (accepted as a diagnostic): the scorer reports the first-run-of-a-round position term per cell and settle (identical builds), never judged. Registration amended before data.
- B3 (accepted): "up to the latest 2 s", not "at least".
- C1 (accepted): `VerifyWithReceipt` sat after `unittest.main()`; it now runs (9 tests).
- C2 (accepted): a same-commit tag push succeeds, so the marker was not create-only. `create_marker` now requires porcelain `*` (created); a test covers same and different commits.
- C3 (accepted): a marker without its action (no ready tag at it; no Deploy run in flight and no tag) and a stale, adopting or unreadable sweep are now `blocked`, failing the job each pass; run-signal fetches `ready/*` for this. An undated preflight attempt is refused.
- Minor (kept): receipt-before-marker can repeat a receipt delta, not a release; the base tag is checked by verify.

**What's next:** v0.5.33 is tagged (3271d52f). Merge under the exact-head gates once CI is green on the corrected head, queue `bench-settle-zero` behind 0.5.33's History runs, read it back and set the policy to the scorer's proposal. Arm the chain for 0.5.34.
**Caveats:** the policy stays at 2 s until the i9 says otherwise. The chain has run only against fixtures and a read-only pass over 0.5.33's real evidence (it found the sweep, judged it no-adoption and fresh, and refused on the claim's pin, as Deploy's verifier would).
**Incidents:** none

**Merged:** #3631 at 9c4ce00d as 9c7e5273 (exact-head gates before and after; all checks green). The claim reopens for its remaining step: queue `bench-settle-zero` behind 0.5.33's History rows (pinned at 1c8aa9ff, untouched), read it back, and change `bench/settle_policy.json` only to the scorer's proposal in its own PR. The 2 s pause stays until then.
