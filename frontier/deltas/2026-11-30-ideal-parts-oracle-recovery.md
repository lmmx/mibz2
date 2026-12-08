claim: ideal-parts-model-renewal
by: claude-code
outcome: done
evidence: PR #1743 (orphaned head f2b9f129); docs/journal/decisions.md, 2026-11-30 "recover orphaned PR #1743"; local `cargo test --release --features "ideal-parts scan-oracle" --test ideal_oracles` on the merged tree: 5 passed, 1 ignored

**What was asked:** `take one`. `brief`'s only CODE RED root was #1743: green, but conflicting with master, its head card at `idea` with no `pr`, so `take-review` refused it and `claim` refused it as pending. The owner authorised its recovery by an independent participant (decisions.md, 30 November). `orphaned-pr-handoff` generalises that path and is in review (#1758); the owner said this one-off need not wait for it.
**What I did:** merged master into #1743's branch (one conflict, the card), set the card to `open` with `pr = 1743`, kept the producer's `tests/ideal_oracles.rs` in `owned_paths` and its dated correction, and cleared the stale `needs_louis`. That asked the owner to strip the PR body's footer; the owner's 30 November rule now tolerates it and the gate strips it, and `no-ai-attribution` was already green on the orphaned head. Added a review receipt for the footer incident. Pushed with a lease on the exact orphaned head, so a sibling doing the same would have been refused, then took the integration with `take-review` (recovered, unattested provenance) and integrated under the ordinary gates.
**Why `open`, not `review`:** `take-review` accepts an `open` head card that names the PR, and after the merge the card is left as it should be: the renewal itself (S's default-route test, driver, analysis, recipe, the registered cell) is still open work. A `review` card on master would point at a merged PR.
**Checked:** the oracle tests still pass after merging master; the fixtures' r/n bands were not moved by intervening `src/` changes.
**What's next:** the remaining renewal scope in the card (step 1 smaller, as the producer's delta says). `orphaned-pr-handoff` (#1758) still needs its independent review; #1743 no longer depends on it.
**Incidents:** none
**Utility:** 2 | cleared the swarm's only CODE RED root and landed a CI gate that had been silently vacuous.
