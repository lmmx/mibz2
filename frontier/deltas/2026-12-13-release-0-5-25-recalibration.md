claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: origin/evidence 0dbe64bf recalibrate-0525/run-20261213T203939Z.tar.gz sha256 39bac95c5b2e651618d8dd7c2562cdcbb01f5fe3315fdbfafc8a63afe13bafa2 (verified locally); run commit cec88ab8; decoder 628eb52d; receipt ended exit 0
verdict: no-adoption

**§5c recalibration at the 0.5.25 candidate `628eb52d`: no adoption in either family; the trims stay.** I read the bundle against `docs/journal/2026-12-13-recalibration-0525-registration.md` (rule frozen before the data). `pin.txt` confirms that the recipe's `src/`, `Cargo.toml`, `Cargo.lock` and `.github/ci_scope.py` are `628eb52d`'s. Neither family is VOID.

- **Pinned family** (14 cells; Holm at α 0.025): two cells reject.
  - `mibz2-occ-8-32` at 10 threads: Wikidata 0.9541 [0.9507, 0.9574]. It is a FINDING, not adopted, because text is 1.1192 [1.0905, 1.1488] SLOWER.
  - `mibz2-occ-3-12` at 4 threads: Wikidata 0.7835 [0.7684, 0.7988], peak memory 0.541. It is a FINDING, not adopted, because text is 1.0251 [1.0070, 1.0437] SLOWER.
  - No other cell establishes a gain. THE CHOICE is none at every count, so the reference stays.
- **Unpinned family** (25 cells): Holm rejects nothing, so the shipped reference stays at every count from 4 to 20.

**Prediction scored.** The registration predicted that every reference would stay except pinned 4, where the lazy retune would adopt again with text inconclusive. Pinned 4 did not adopt. Text there now resolves SLOWER, as the 7 December §3.5 gate found for the same retune (1.0373 [1.0133, 1.0619] against v0.5.23). The rest of the prediction held. No MONODROMY prediction was computed (as registered).

**Release consequence.** No retune ships. `preflight_recalibration` for a receipt at `628eb52d` is `completed` at commit `628eb52d…` with this bundle as its evidence. Under the owner's 13 December scope decision (0.5.25 includes OSF if it adopts), this recalibration is the packaging-only candidate's §5c evidence, and it is kept as evidence if OSF's merge supersedes the pin.

**Next:** read the `628eb52d` §3.5 preflight (running since 21:32Z) with `release_preflight.py judge`. OSF's adoption panels at `2c853c44` decide whether the candidate moves.
