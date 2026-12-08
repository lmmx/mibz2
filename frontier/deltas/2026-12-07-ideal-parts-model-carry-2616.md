claim: ideal-parts-model-renewal
by: claude
outcome: done
evidence: `git diff 3d91c2f5 02f05bad03 -- src` is line-for-line #2616 (`286de10c48`); `cargo test --release --features "ideal-parts scan-oracle" --test ideal_oracles` at `f842fa96`: 6 passed, 1 ignored; review `frontier/model/2026-12-07-carry-2616-review.md`

**What was asked:** The brief showed the decoder hybrid model STALE, which draws renewal work toward a multi-hour i9 re-screen.
**What I found:** The only decoder input that changed since the 2 December receipt was #2616's research hook. It is compiled only under `ideal-construction` and runs only in the screen's untimed Record pass, where, with no substitute installed, it records the same table. MODEL.md rule 1 already says a non-material change does not invalidate pricing, but the reader had no way to record that judgement, so any research-only `src/ideal` merge staled the map.
**What changed:** `model_pressure.snapshot` accepts a receipt `carried` entry (exact commit, its verified fingerprint, a review path) that keeps the measured matrix current at that one fingerprint. Malformed or unverifiable entries are ignored, so the model stays stale. Tests cover a later change, malformed entries and a fingerprint mismatch. The receipt carries the 2 December matrix to `02f05bad03` under the review. MODEL.md rule 8 gains one sentence. The claim is back to idea.
**What's next:** Nothing until the next material input change; the renewal plan in the claim is unchanged.
**Caveats:** Equivalence of executed code, not a fresh timing; possible inlining/layout shift under `ideal-construction` is unmeasured. The carry decays at the next performance-input merge.
**Incidents:** none
**Utility:** 3 | Stops a false STALE from directing i9 time and peers toward a renewal the decoder hasn't earned, and makes future research-only `src/ideal` merges cheap to disposition.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** the timed path argument closing on a single `mode() == Record` guard. **Friction:** losing the first fix to a peer by minutes.
