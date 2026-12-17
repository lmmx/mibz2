claim: release-settle-and-chain
by: claude-code
outcome: partial
evidence: examples/ab.rs (bench 3.10.0), bench/settle_policy.py, bench/settle_zero.py, bench/release_chain.py, docs/journal/2026-12-17-settle-zero-registration.md

**What was asked:** remove the 2 s settle that dominates release i9 time, test settle 0 against 2 first, and chain sweep to preflight to release automatically; leave 0.5.33 untouched and merge nothing before its tag.
**What I found:** the settle was two things at once: the busy-process check and its idle sample. In the 0.5.33 sweep, settle-2 runs logged a median 0.04 cores of other load before and 0.1 during runs, so the sample guarded against nothing it could not see from the runs themselves. Locally, 12 runs took 3.4 s at settle 0 against 25.3 s at settle 2; a competing three-core load was caught after one run and waited out, as before.
**What changed:** `ab run --settle 0` reads the others from the invocation's latest 2 s of runs and the runnable count, sampling 2 s only before the first run or when busy; `--settle-at T=S` pauses per thread count; `gate` in each record. `bench/settle_policy.json` (still settle 2) feeds the preflight, screen/whole-output, release-scaling and in-memory recipes, and is required of every sweep after 0533; it is passed only to an ab with the gate, so 0.5.33's own harness runs as before. `bench-settle-zero` and its frozen rule. `bench/release_chain.py` with run-signal.yml's `release-chain` job, `bench/release-chain.toml` (unarmed), RELEASING §3.6 and §5.5.
**What's next:** after v0.5.33 is tagged: merge, queue `bench-settle-zero` behind 0.5.33's History runs, read it back and set the policy to the scorer's proposal. Arm the chain for 0.5.34.
**Caveats:** the policy stays at 2 s until the i9 says otherwise. The chain has run only against fixtures and a read-only pass over 0.5.33's real evidence (it found the sweep, judged it no-adoption and fresh, and refused on the claim's pin, as Deploy's verifier would).
**Incidents:** none
