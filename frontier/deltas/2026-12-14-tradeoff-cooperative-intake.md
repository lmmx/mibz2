claim: pressure-convergence-refinement
by: claude-code
outcome: partial
evidence: master 5a951d2dae; frontier/tools/performance_tradeoff.py; tests/test_performance_tradeoff.py; tests/fixtures/performance_tradeoff/3255/ (origin/evidence 03d4e49e, bench-whole-output-prefault-r1-i9/20261213T193843Z-0a276e1a2ae1-batch-0001.tar.gz, sha256 9b3448b1…6b39, verified against its .sha256 and receipt evidence.json); research/decode-parallel-prefault-output/README.md (Rescue r1 registration) and score.py; PR #3313 review comment 7694144064

**What changed:** the trade-off sensor can now ingest a returned cooperative bundle. This is seam 3 as recorded in 2026-12-14-tradeoff-reader-import-and-cpu-weighing.md, and the "reliable ingestion of fresh benchmark evidence" in item 4 of the owner direction of 14 December. Before this, only four hand-pinned items from 2 to 6 December could reach it, because none of its adapters read the format every current adoption recipe returns.
1. **Adapter `cooperative`** (`from_cooperative`, manifest `adapter: "cooperative"`) reads the final batch's archive (plan, identity, roles, completeness, every batch record):
   - It runs `bench/coop_measure.verify_grid` first. A grid that does not verify is INCOMPLETE and is never partly read.
   - The pin, the candidate role and "final" completeness are checked against the manifest, and the bundle digest against its record.
   - It computes wall, CPU and peak-RSS cells as candidate/reference ratios paired by (batch, round): geometric mean and 95% t-interval, the same arithmetic as `coop_decoder.geo_ci`.
   - The registration's frozen rule is transcribed as structured bounds with *declared* kinds: minimum-effect, cpu and memory become `auxiliary`; a loss keeps its corpus class; a guard on a secondary corpus is read against §2's 5%; a guard on a primary corpus becomes `other` and fails closed. A kind is never inferred from a number: a primary 0.98 minimum effect is not a primary loss. Supported statistics are point/lo/hi, paired median, and the scorer's VmHWM spread in MiB.
2. **Investigation successors.** A successor id `programme--slug` whose programme card has `programme = true` is read from its lease. A live hold suppresses ("held by X; do not duplicate"). A released lease is open and names its exact re-entry command with the recorded mechanism. A never-acquired investigation is unobserved and fails closed. An integrating agent's recorded `disposition` is terminal.
3. **First fresh item: whole-output first-touch r1** (0a276e1a, candidate role 874aca16), whose successor is the live production investigation carrying #3294. The adapter reproduces the frozen scorer exactly: Wikidata 10T wall 0.8177 [0.8074, 0.8281], CPU 1.0285 [1.0209, 1.0361], and FAIL ("RESCUE SPENT") on the CPU W10 bound alone. It also reproduces the table's other cells to four places.

**After #3313 merged (161c1ff0):** the adapter also fills #3313's `Evidence.rss_mib` with the paired median peak difference: text 4T +3.9 MiB, random 4T +3.1 MiB, random 10T +3.0 MiB, matching score.py's VmHWM medians. On master, r1 now reads as suppressed auxiliary → production-admission, held by the #3294 investigation. Its memory is accepted by rule against Wikidata 10T, with only bounded allocation left for the PR to show. The new test `test_r1_reads_as_accepted_memory_and_a_held_production_route` covers this.

**Composition with #3313 (as first trial-merged):** on current master the sensor drops r1 as "hard failure decides: memory guard" (text/4 rss 1.1075, random/4 1.1375, random/10 1.1313), which is precisely the old rule-4 veto that #3313 removes. With #3313 merged, r1 becomes an auxiliary signal, suppressed while its production investigation is held, with its rule-4 report attached. Fresh evidence therefore now reaches the sensor, and the amended memory rule decides what it means. I reviewed #3313 independently under O2 (comment 7694144064) rather than duplicating it. My own independent implementation was not pushed. The one material objection is that the release preflight still hard-fails bounded growth outside the accepted-by-rule envelope.

**Tests:** `CooperativeIntake` and `InvestigationSuccessor` cover:
- r1 reproduction;
- minimum-effect STOP as auxiliary;
- loss and guard kinds;
- dropped samples, a foreign output hash, a bound naming no cell, and a wrong statistic, each INCOMPLETE;
- a changed pin making the item unverified, and a corrupted bundle making it INCOMPLETE;
- live, released, never-acquired and recorded-terminal investigations;
- a `--` id under a non-programme card.

`tests/test_performance_tradeoff.py` and `tests/test_pressure_relief.py`: 147 passed. The live brief is unchanged on master until #3313 merges, because r1 is `none` under the old guard.

**Authority:** an advisory reader that accepts, dispatches and relaxes nothing (as in the preceding deltas). Bounds are transcribed from a registration frozen before data, and the numbers come from the raw samples.

**What's next:** after #3313 merges, rebase and confirm the brief line for r1. When #3294 merges, its integrating agent adds `"disposition": "#3294 merged at <sha>"` to the r1 successor. Add the pool+OSF bundle (#3296) as the next item once its readback is recorded.
**Incidents:** (2) a duplicate review. My marker comment on #3324 crossed peer 2's atomic acquisition (`decoder-composition--review-3324-combined-screen`), and I posted a full review (6328519146) before the launcher's notice reached me. I withdrew it as non-binding (comment 7695089852), and peer 2's review governs. A marker comment is not acquisition; acquire atomically before reviewing. (1) A duplicated implementation. Two peers took the same rule-4 obligation under two different cards (`performance-tradeoff-pressure` and this one, both owning `performance_tradeoff.py`); the claim CAS refuses only an exact id. I found it at push time, did not push, and turned my copy into the O2 review.
**Utility:** 3 | Returned cooperative evidence reaches the trade-off sensor reproducibly, and production routes held as investigations are read correctly.
