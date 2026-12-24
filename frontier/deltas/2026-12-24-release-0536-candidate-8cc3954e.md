claim: release-0-5-36
by: claude-code
outcome: partial
evidence: candidate 8cc3954e253cae5d514de5836eddbbcaa769ce29, base de62367f42d7912b58bc93cbffe32e556aa2a11a; paired Benchmark run 51537713388; bench/release_inputs.py on 06f2cce2..8cc3954e

# 0.5.36 is requalified at 8cc3954e, with #3910 and #3628

This carries out the owner's decision of 24 December (decisions.md). The earlier candidate `06f2cce2` stays failed: no waiver, no repeat.

| gate (RELEASING section 3) | state when written |
|---|---|
| 1. checks on the candidate | Test 51537457652 and the site build 51537457651 were cancelled at 07:39 UTC by the next push to master (#3968); both are to be re-run on the candidate, the rest are running |
| 2. paired Benchmark against v0.5.35 | dispatched at 07:38 UTC, run 51537713388 |
| 3. feature retention review | done, below |
| 4. worker-count sweep | registered in docs/journal/2026-12-24-recalibration-0536-combined-registration.md, not yet run |
| 4. low-thread repeat | carried over from `06f2cce2`: #3628 touches only `src/placed/contiguous*`, which neither arm of that run calls |
| 5. i9 preflight | queue row names this candidate; the ready signal is left to the release chain |

**Feature review.** `Cargo.toml` is unchanged since v0.5.35, so the review recorded there stands (docs/journal/2026-12-22-release-0535-published.md, section 3.3). Still proposed for removal, each in its own PR and not in this release: `elim-pair33`, `spell-xmm8`, `atlas-fused-seal-wire`, `atlas-elim-v6c` and `atlas-stack`.

**Known before the preflight:** the gate's stream decoder has the same source as v0.5.35's, but its code moves again. In a local build of master with #3628's head it moved by 2,448, 192 or 176 bytes. On unchanged code the gate has flagged 5 of 60 primary cells as slower, so a run has roughly an 18% chance of at least one false flag among its eight Wikidata cells. That is context for reading a result, not a reason to set one aside.

**Next:** re-run the cancelled checks when master is quiet, read the sweep and the paired Benchmark, then arm the release chain.

incidents: master's Test and site groups cancel a run in progress on every push, so a records-only merge cancelled the candidate's checks
