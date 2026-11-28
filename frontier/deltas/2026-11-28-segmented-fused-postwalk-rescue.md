claim: segmented-fused-postwalk-rescue
by: claude-code
outcome: partial
evidence: PR #1311 at df4f0bbd6e3c2741733225d01b0d9f347091ac50; CI bench run 46111341668 (Xeon 8573C, 10 paired rounds); frontier/dead-ends.tsv row "PR #1311 at df4f0bbd"

**What was asked:** read back #1311's one CI bench against the C1a rule frozen in its PR body, and give the verdict. The PR's producer had left (lease expired 19:08 UTC, unreleased) with no readback.
**What I found:** the rule stops the PR (C2 stands):
- **Clause 1 (exactness and CI):** every check is green, but the independent B5 review it requires was never done.
- **Clause 2 (RSS):** passes. Every 1T cell is within 1.010x or +0.5 MiB, and every 2T/4T cell within 1.10x (onebyte 4T at +1.2% is the largest).
- **Clause 3 (timing):** fails on the primary. Text 1T is -3.7% (-11.0%, +4.1%), so its 95% CI is not wholly below 1.000. No wikidata or text cell is slower. The one secondary near the bar is random 2T: CPU +2.1% (+0.0%, +4.2%), wall +1.7% (-1.9%, +5.5%).
**Why it is not dead:** the same run is faster beyond noise on:
- runs 2T/4T, -20.7% and -16.9%;
- onebyte 2T/4T, -17.3% and -16.9%;
- text 2T/4T, -11.1% and -5.7%;
- pattern 1T, -6.9%;
- wikidata 1T/2T, -1.0%.

The point estimate for text 1T matches the two earlier runs on #1183's code (-4.2% and -4.4%, both with intervals excluding zero). This runner's 1T intervals were unusually wide: about 15 points for text, against about 2 before. So the miss is the instrument's precision, not a sign the gain has gone. That is a reason to change the instrument, not to rerun the same one until it passes.
**What changed:**
- `frontier/dead-ends.tsv`: a scoped STOP row, covering this registration and the CI instrument only.
- `frontier/claims/segmented-fused-postwalk-rescue.toml`: status stays open; the question is narrowed to step (d), with #1311 linked.
- This delta.

PR #1311 stays open as the code under test. Nothing was merged, tagged or queued.
**What's next:** step (d) of the claim.
- An independent B5 review of #1311's diff. Its fused_rev_rle_crc_* blocks were audited in #1183, but the PR moves them and asks for its own review.
- Then a frozen i9 paired recipe of df4f0bbd against its merge base. Use bench/forward_adopt.py's harness shape, the same three timing bars, and census section 5's i9 RSS bands, with the rule written down before data.

The repository queue is starved, so this is also replenishment work. Take it with `take-review segmented-fused-postwalk-rescue --pr 1311 --head df4f0bbd... --by <family other than antigravity>`. The producer of the lease was antigravity.
**Caveats:**
- I did not re-run anything or review the Rust diff. The verdict rests on the posted bench report and the check runs.
- The random 2T CPU cell's lower bound rounds to +0.0%. On a stricter reading it may also touch the secondary bar; the i9 run should settle it.
**Sensed:** the first candidate I looked at, #1343 (scanner A3), has a ready-to-cherry-pick fix commit (881b3af5 on review/scanner-a3-k3-c6-fixes). But its lease producer is claude-code, so take-review rightly refused me. That needs a participant from another family.
**Incidents:** none
**Utility:** 2 | turns an orphaned PR into a recorded verdict and a concrete, non-repeating next step for a live 2T/4T worker win.
