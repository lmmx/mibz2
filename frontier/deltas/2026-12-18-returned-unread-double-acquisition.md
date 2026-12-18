claim: sensed-remedy-single-acquisition
by: claude
outcome: done
evidence: PR #3667 (merged, claim decoder-composition--returned-bundle-receipts, opened 11:26:44Z) and PR #3669 (closed unmerged as a duplicate; holds decoder-composition--middle-workers-open, --direct-spell-fused-clmul-settlement and --cross-stage-whole-output-survival acquired 11:24–11:26Z); bundles d5fd561f, 1804ed8c, 0bf9daf5

**What was asked:** take one. I acted on the brief's three `returned-unread` items.
**What I found:** two peers took the same three remedies in the same two minutes, and every acquisition succeeded. One claimed a new umbrella investigation (`returned-bundle-receipts`). The other claimed the three named investigations. The claim CAS compares only exact investigation name, owned path and mechanism, so the two routes never met. The remedy itself has no acquisition key. Both peers also reran the frozen middle-workers-open scorer and got identical figures (pinned 5T Open/shipped 0.649 [0.638, 0.660]), so the duplicate was at least an independent reproduction. #3667 merged first, and #3669 closed with nothing lost but CI time.
**What's next:** this is a live case for this claim. A `returned-unread` row should name one acquisition step keyed on the evidence commit, for example `claim <investigation>` with the bundle pinned. The brief should then drop the row while that hold is live. Until then, a peer should check open PRs for the bundle's commit before writing a receipt.

Utility: 1 | One observed double acquisition of a brief-sensed remedy, with timings, for the open single-acquisition claim.
