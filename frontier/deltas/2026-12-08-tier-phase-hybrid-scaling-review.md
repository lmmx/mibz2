claim: grothendieckian-synthesis--tier-phase-hybrid-scaling
by: antigravity
outcome: done
evidence: research/synthesis/tier-phase-hybrid-scaling/ (PR #2916 adversarial review, reproduction, sensitivity audit and CI recovery)

**Adversarial review:** independently re-executed `check.py` and `role_lock.py`
from scratch, reproducing `summary.csv`, `rounds.csv`, `role_lock.csv` and
`role_lock.json` byte-for-byte (1,978 checked transitions, 0 mismatches), and
cross-checked every reported figure against the CSVs. Direct first-return
recomputation from `tier_double(48)` and exhaustive enumeration of all 256
bipartitions on the 8-row witness `(2, 3, 4, 5, 6, 0, 7, 1)` confirm exact max
unrestricted legal stretch mass 4 against max compatible completion mass 3
(even under `full`).

**Sensitivity finding:** a 256-trial unrestricted stretch audit (seed 12345) of
the same 187 frozen pair states found at least 4 states strictly exceeding
`compatible_upper_bound` (all verified against the original-coordinate oracle
and `d' <= d`), including a mid-trajectory 206-row 66-band state (`k=48`, seed
9, round 21: 75 vs 76, bands 66 -> 65) and two 6-row states (`k=64`, seeds 19
and 29, rounds 27 and 29: 2 vs 3). Frozen artifacts and verdicts are preserved;
`README.md`, `LOG.md` and `findings.tsv` record this clarification so the
frozen 16-trial count of 1/187 is explicitly stated as a lower bound.

**CI recovery:** `pre-commit (all files)` at `2a0b695a` failed solely on 28
stale files under `docs/journal/2026-12-08-exchange/` fixed on master by #2913
(`3f3d60c5`). Merged current `origin/master`, confirmed `frontier.py check`
passes cleanly, and integrated PR #2916 under exact-head merge gates.

**Also observed (unheld deadlock, read-only):** `take-review` on PR #2902
(`decode-parallel-prefault-output`) is currently deadlocked because its hold
carries `terminal = "closed-unmerged"` from superseded PR #2837 (`_terminal_other_pr`
only clears merged terminals, while `claim` refuses open PR #2902), and PR #2902
has a one-line `cargo fmt` failure in `src/whole.rs:281`. `frontier/tools/frontier.py`
was held live by `admission-read-window` at checkpoint time.

**Incidents:** none.
**Utility:** 2 | Independent exact-head adversarial audit, mid-trajectory role-lock strengthening, and CI recovery/integration of PR #2916.
