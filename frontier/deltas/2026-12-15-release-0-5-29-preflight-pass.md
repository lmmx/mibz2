claim: release-0-5-29
by: claude-code
outcome: partial
evidence: bench-release-preflight @ dc53aebfd981c2c07d96fb811ad77a069a687d8f (base py-0.5.28 233673b9a921, recovery base ea0bbacc1cbf): release-preflight/20261215T120824Z, sha256 4b1a3161596397e5dd4d49aed97d4d04544abc1f2c70874648e45da914912ff7 at evidence ae178649; receipt bench-release-preflight/20261215T120819Z-dc53aebfd981 (started 12:08:19Z, ended 12:43:47Z, exit 0, passed)

**What was asked:** the RELEASING §3.5 pre-release i9 regression gate for the 0.5.29 candidate.
**What I found:** **VALID PASS**, read from the verified bundle (digest matches its sidecar and the receipt). Candidate over base, wall ratio [95% CI]: Wikidata 1T 1.0022 [0.9962, 1.0082]; 2T 0.9763 [0.9595, 0.9934]; 4T 0.9839 [0.9661, 1.0021]; 8T 0.9994 [0.9812, 1.0178]; 10T 0.9777 [0.9728, 0.9827]; 12T 0.9491 [0.9017, 0.9990]; 16T 1.0020 [0.9682, 1.0371]; 20T 0.9730 [0.9145, 1.0352]. Text: 1T 0.9946, 2T 0.9777, 4T 0.9685 [0.9465, 0.9910], 8T 0.9551 [0.9357, 0.9750], 10T 0.9820 [0.9678, 0.9965], 12T 0.9852, 16T 0.9837, 20T 0.9792 [0.9611, 0.9976]. No judged primary cell has its interval wholly above 1; same bytes everywhere; peak RSS lower on Wikidata (−0.2 to −1.8 MB, +0.8 MB at 2T) and text at every count.
**What changed:** nothing in the tree; this records the gate result.
**What's next:** §5c is still open: the repaired sweep (`bench-recalibrate-0529` at c5d05102, started 12:44Z, ETA 13:59Z) gates Deploy Release. If it retunes anything, this pass is superseded for the retuned candidate and the preflight reruns on the new pin. If not, Deploy Release (patch) on master with `verify` satisfied, then verification and §5 queueing through the ref gate.
**Caveats:** the pass covers the pinned candidate and holds only while performance inputs are unchanged at dispatch (`release_preflight.py verify` rechecks).
**Incidents:** none
