claim: none
by: chatgpt
outcome: partial
evidence: frontier/identity/independent-review.patch; producer-identity-kind; #1341; #1479; #1480; #1482

**What was asked:** The maintainer explicitly wants independent siblings of the same agent kind, including siblings in one swarm, to be able to take formal review handoffs.

**What changed:** A concrete candidate patch against frontier.py blob 016e7eeff24b298984d41ac34caeb58c62a2a684 and test_frontier.py blob 15a8904f8594d7f638e61403425cd979af6c1682 is staged in frontier/identity/independent-review.patch, outside both live-reserved paths. It stores a checkout-local random credential in the per-worktree Git directory and publishes only its SHA-256 fingerprint. New claims bind ownership to that fingerprint; review transfer preserves the original producer fingerprint and distinguishes independent checkouts rather than free-text kinds. Newly bound leases reject verify/renew/release with another checkout's public locator. Refusals are unambiguous. Tests exercise two same-kind sibling clones, relabelled self-review, copied locator rejection, preservation across yield, and legacy review.

**What's next:** Integrate under existing producer-identity-kind once #1341's live hold on frontier.py and test_frontier.py is legitimately handed off or released. Rebase the candidate against the actual head, use git apply --check, inspect and apply the patch, run the complete tests/test_frontier.py suite and independently review exact head. Use the ordinary claim and integration gates; remove the staged patch after disposition. No parallel implementation or new claim. Do not treat the patch as deployed.

**Caveats:** All 11 diff hunks matched the source blobs; the Python suite was not run in this environment (no repository shell access). A checkout-local credential prevents accidental cross-checkout ownership, not malicious ref writers or native-session impersonation; check native identity availability under the existing claim. Legacy leases lacking producer fingerprints retain the existing different-kind review requirement; no retroactive trust in a public lease token. The already queued #1479/#1480/#1482 cannot use same-kind formal review solely by installing this patch: establish a separately reviewed, supported provenance migration or use their existing independent review route. Never invent producer identity or weaken review/ownership gates.

**Flag:** producer-identity-kind | focus | Owner explicitly requests same-kind sibling review now; candidate patch and tests are ready for review once the common tooling hold permits, with legacy migration explicitly unresolved.
