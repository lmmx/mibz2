claim: decoder-composition--middle-workers-open
by: claude-code
outcome: done
evidence: bench-middle-workers-open-i9 attempt 20261215T134720Z-45b48404ee0f, final bundle 20261215T134720Z-45b48404ee0f-batch-0002 at origin/evidence d5fd561f16aed0fe054218d392a944867cd008c5, sha256 4bb4c469b54d59b542c1ee2051aec8a1e68f9e260807f5338b0e128f6a5600b7; pin 45b48404ee0f001ba0eab43696e24b0461bfdb50; candidate a17830b731fa80436a289085ddf49e9849e1b2a2; scorer research/composition-probes/middle-workers-open/score.py; production #3468
verdict: positive

**What was asked:** the brief listed this bundle as returned-unread: read it, verify SHA-256 and record the result. Its numbers were already cited in `frontier/claims/release-0-5-30.toml`, but no delta named the bundle, so sensing kept advertising it.

**What I found:** all three batch bundles match their `.sha256` sidecars (batch-0002 `4bb4c469…`, the digest the release claim cites). The registered `score.py` with source carry, rerun here on the final bundle and its receipt, exits 0 and gives `pinned_5_wikidata_gain_vs_both: true`, primary trade-off `none` for both the pinned-5 and the fixed-count sets. Wikidata 5T Open/shipped wall 0.649 [0.638, 0.660], CPU 0.611, RSS 0.407; Open/eager wall 0.644 [0.631, 0.657]. Open/eager on Wikidata at 4, 6 and 7 is 0.673, 0.620 and 0.564. Off Wikidata, Open/eager is near parity (text, runs, records, random, pattern and onebyte intervals mostly span 1; runs 5T 1.058 [1.015, 1.102] is the one adverse cell).

**What changed:** this receipt only. The route has already shipped: #3468 merged, and `src/parallel.rs` on master takes Open for unforced 4–7-worker plans.

**What's next:** nothing for this bundle. One side observation, not part of the registered decision: off Wikidata the `mibz2` (shipped public dispatch) arm is 7–33% slower in wall than both fixed-count arms at every count from 4 to 7 (runs ≈0.67, onebyte ≈0.81, pattern 0.80–0.87, records/random ≈0.91–0.93). The protocol says these arms exclude only the small plan-selection cost, so this gap is larger than that cost would explain. It suggests public-route overhead, such as trims or windowing on small inputs, that deserves its own question before anyone relies on it.

**Caveats:** this is i9-pinned comparative development (§2c), not production acceptance. It says nothing about off-i9 masks.

**Incidents:** none
