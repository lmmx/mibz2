claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: origin/evidence 9d2988b5 recalibrate-0524-a6a/run-20261207T054112Z.tar.gz sha256 b871905f8121ded8e39719cc6d40d4d66fdf99f842bc26530e4f81dddf58d16d (verified locally); recipe f48b0fad; decoder pin fad4dc5a (pin.txt)
verdict: adopts-pinned-4

**What was asked:** read the §5c worker-count recalibration for the 0.5.24 candidate, which now carries the guarded A6a V2 (#2663), and record its verdict (RELEASING §3.4 and §5c.4; stop_test 4).

**Identity:** i9-10900K, rustc 1.99.1, started 05:41Z and ended 06:34Z, exit 0. `pin.txt` names `src/`, `Cargo.toml`, `Cargo.lock` and `.github/ci_scope.py` at `fad4dc5a`. There are 648 pinned and 1152 unpinned records.

**Verdict** (frozen rule, Holm at alpha 0.025 per placement):

*Pinned family (14 cells).* At 4 threads, `mibz2-occ-3-12` over the shipped `mibz2-oce-3-12` **ADOPTS**:
- Wikidata 0.7749 [0.7665, 0.7835], p 9.79e-15;
- text 1.0143 [0.9990, 1.0299], inconclusive;
- random 0.9971 [0.9733, 1.0214], inconclusive;
- peak memory 0.532 on Wikidata.

Also in the pinned family:
- `occ-8-32` at 10 threads rejects Holm on Wikidata (0.9466) but fails the text guard (1.1443 SLOWER): a finding, not adopted.
- Every other pinned cell is NOT ADOPTED.
- THE CHOICE at 10, 8 and 6 threads is none.

*Unpinned family (25 cells).* No cell rejects Holm. THE CHOICE is none at every count.

**Against the registration's prediction ("THE CHOICE: none"):** wrong at pinned 4 threads. In the 0.5.24 sweep (#2387) the same cell was "A FINDING, NOT ADOPTED": Wikidata 0.8604, but text 1.0237 SLOWER. With A6a V2's lighter worker, Wikidata improves to 0.7749 and text no longer fails the guard. So the A6a cost change moved the pinned 4-thread choice from eager to lazy, as RELEASING §5c anticipates. No MONODROMY model prediction was computed (not run).

**Action:** the retune ships in this release (§5c). In PR #2703, the pinned 4-thread trim becomes lazy (`trim_cell`: `(TRIMMED_AT_FOUR, true)`). Workers (3) and window (12) are unchanged; only the kernel changes, from `Cells` to `OpenCells`, exactly the arm measured. The tests encoding the eager choice are updated, and the full test suite and clippy are clean. This is a C6 adoption with one independent review (RELEASING §5c.2, RULES O2). Once it merges, the §3.5 preflight running at `fad4dc5a` is superseded. Its result is retained, but it is not the gate. The final candidate is pinned at the retune's merge, and §3.5 runs on that pin against v0.5.23.

**Incidents:** none
**Utility:** 3 | a 22.5% Wikidata wall-time cut at the pinned 4-thread cell, with half the peak memory, found by the mandatory recalibration and shipped with the release.
