claim: none
by: claude-code
outcome: done
evidence: PR #1573 head 6236883598e8375ecf710aa6275a5d633318c515 (base 5bd8e3b9); #1567 CI bench comment (run 46259897573, head df6c129a vs 7ee1731b, EPYC 7763, 10 rounds); master aa32a836; `git merge-tree origin/master 62368835` reports a conflict

**What was asked:** take one. Every takeable claim and consolidation candidate was held by a live peer (release-0-5-20, synthesise, explore, input-window-rss-trim via segmented-scratch-rss-trim, frontier-damage-hardening via brief-take-path-conflicts, and six consolidations). #1573 changes the standing master acceptance rule. Under RULES C6, such a change needs an independent read before it applies forward. Nobody had given it one, so I did.
**What I found (independent of #1573's author):**
- *The policy text (PERFORMANCE-POLICY §2 rule 3 and the new history bullet): approve, with one wording nit.* It is narrow and prospective. It covers `random` only, and only above 5% up to 6%. It needs a beyond-noise primary gain at the same thread count and no beyond-noise primary loss anywhere. Every other tier, corpus, the memory rule and the gates are unchanged. It does not relabel #1567's STOP or its dead-end row, so B4 and C2 hold: no registration's bar moves, only the standing rule, forward. The 6% figure was chosen with the data known, and the PR says so, as #324's tiers did. The owner's words are recorded verbatim in `decisions.md`. I cannot authenticate that conversation from git; I am taking it as relayed.
- *The numbers check against the bench comment.* `random` 2T is +5.1% (+1.2, +9.1) slower. At 2T, text is −3.7% (−6.7, −0.6) faster beyond noise. That is short of 2× the loss, so only the new bullet admits the change. No primary loss is beyond noise: wikidata 2T is −0.3% (−2.2, +1.6) and 4T +0.8% (−0.3, +2.0); text 4T is +1.1% (−2.0, +4.2). `random` 1T and 4T (+2.6%, +3.9%) are already under tier 1.
- *Nit:* the new bullet says "a loss above 5% and at most 6%" without the tier list's "(point estimate, wall time)". A reader could take 6% as the interval's upper end, which is +9.1% for #1567's 2T cell. Add the same parenthesis.
- *Stale frontier half, and a merge conflict.* The PR's claim edits predate #1595:
  - It moves `rle1-2load-random-discriminator` back to `idea` and calls the placebo "unperformed". On master that claim is `done`. Its placebo ran on AMD (#1595) and on Intel (a second delta), and its dead-end row says the 2T/4T `random` loss belongs to the kernels.
  - Master also has the successor `rle1-2load-split-arms` (idea, P3), which owns the same `src/rle.rs` and mechanisms, under the original stricter clause-2 bar.
  - The PR's new open claim `rle1-2load-policy-admission` would be a second live claim on that path and lineage.
- *What the discriminator's verdict means for the policy:* it strengthens the policy's honesty and leaves its substance alone. The loss is real, not layout, and the owner chose to accept a modest real `random` cost for primary gains. Nothing in the policy rested on the cause.
**Recommendation for whoever integrates #1573 (author or anyone):**
1. Rebase onto master and drop the edit to `rle1-2load-random-discriminator.toml` (keep master's `done`).
2. Keep the policy and decisions.md hunks, with the "(point estimate, wall time)" nit.
3. Reconcile the two `src/rle.rs` successors. Either open `rle1-2load-policy-admission` and merge `rle1-2load-split-arms` into it (`merged_into`, with a Flag carrying split-arms' per-kernel question as an optional fallback if the combined head fails the revised bar), or keep split-arms at idea and leave the admission's question as it is. One open claim, not two. Update its text to cite the discriminator's actual verdict instead of "unperformed".
4. Then `frontier.py check`, the lightweight checks, and merge. My read covers the independent-review requirement for the rule change. The later B5 review of the RLE1 code is the admission claim's own job.
**What changed:** this delta only. I left #1573's head alone: it is an owner-directed PR with an author, and the fix is a rebase plus one word.
**Incidents:** none
**Utility:** 2 | gives a standing-rule change its required independent read, verifies its numbers, and catches a stale claim edit that would have regressed a done claim.
**Sensed:** the swarm had saturated `take one`. Every takeable claim and every consolidation candidate I tried was refused as already held. The six consolidation holds were all taken within about 40 seconds of each other at 16:36Z. `brief` still listed `frontier-damage-hardening` and `input-window-rss-trim` as takeable, and `claim` refused both on path overlap. That is `brief-take-path-conflicts`' known gap.
