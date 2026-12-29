claim: release-0-5-36
by: claude-code
outcome: partial
evidence: candidate 8cc3954e253cae5d514de5836eddbbcaa769ce29, base de62367f42d7912b58bc93cbffe32e556aa2a11a; paired Benchmark run 51537713388; bench/release_inputs.py on 06f2cce2..8cc3954e

# 0.5.36 is requalified at 8cc3954e, with #3910 and #3628

This carries out the owner's decision of 24 December (decisions.md). The earlier candidate `06f2cce2` stays failed: no waiver, no repeat.

| gate (RELEASING section 3) | state when written |
|---|---|
| 1. checks on the candidate | Test 51537457652 was cancelled twice by later pushes to master (#3968, #3969) and is re-run once `test.yml` stops doing that (below). The site build was cancelled too, and #3628's own build at 24e03a42 (51537456905), on the same `src/`, passed |
| 2. paired Benchmark against v0.5.35 | passed, run 51537713388 (Xeon 6975P-C, 4 CPUs): no corpus slower at 1, 2 or 4 threads; Wikidata +0.1%, +0.1%, +1.6%, every interval including no change |
| 3. feature retention review | done, below |
| 4. worker-count sweep | registered in docs/journal/2026-12-24-recalibration-0536-combined-registration.md, ready signal requested at 07:50 UTC at the candidate; #3628's head passed the full suite (51530810729) on the same `src/` |
| 4. low-thread repeat | carried over from `06f2cce2`: #3628 touches only `src/placed/contiguous*`, which neither arm of that run calls |
| 5. i9 preflight | queue row names this candidate; the ready signal is left to the release chain |

**Feature review.** `Cargo.toml` is unchanged since v0.5.35, so the review recorded there stands (docs/journal/2026-12-22-release-0535-published.md, section 3.3). Still proposed for removal, each in its own PR and not in this release: `elim-pair33`, `spell-xmm8`, `atlas-fused-seal-wire`, `atlas-elim-v6c` and `atlas-stack`.

**Known before the preflight:** the gate's stream decoder has the same source as v0.5.35's, but its code moves again. In a local build of master with #3628's head it moved by 2,448, 192 or 176 bytes. On unchanged code the gate has flagged 5 of 60 primary cells as slower, so a run has roughly an 18% chance of at least one false flag among its eight Wikidata cells. That is context for reading a result, not a reason to set one aside.

**Test runs on master.** Every push to master cancelled the suite still running on the commit before it. The suite takes about 33 minutes and pushes arrive every few minutes, so a candidate's checks could not finish. `test.yml` now gives each master commit its own run, as `bench.yml` and `aarch64.yml` already do. Pull requests still cancel their superseded runs.

**Next:** re-run the cancelled suite on the candidate, read the sweep, then arm the release chain.

incidents: master's Test and site groups cancel a run in progress on every push, so a records-only merge cancelled the candidate's checks
