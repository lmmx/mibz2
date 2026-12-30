# When can we reuse an evacuation count?

**ChatGPT Astra chat, Tuesday 29 December 2026, London.** Follow-up to [The five blocks and the 4,069 codes](../2026-12-29-evacuation-census/README.md).

[Technical argument](investigation.md) · [Corpus experiment](contract.py) · [All 233 predictions](predictions.tsv) · [Results](results.txt) · [Quick audit](audit.py)

**The smallest change that would have prevented the mix-up is to identify the rule that produced each count.** At a fixed input, layout and unit, the three rules need three distinct labels. Use one versioned policy identifier. The implementation of that policy specifies two decisions.

1. **When can we decide to move the unread codes?** Only when entering a page, or also after a long word?
2. **Which output position do we use?** Bytes spelled so far, or the position after expanding or contracting the runs already committed?

If an agent asks for the cost of a plain copy, a page-only estimate should trigger a request for the missing calculation. For an explicit comparison the agent can show both values with their labels. A shared name such as `evac_codes` made it too easy to treat the two as interchangeable.

## Try two real blocks

| Block | Page entry only | Plain | Settled |
|---:|---:|---:|---:|
| 166 | 54,838 | 54,838 | 54,821 |
| 381 | 25,324 | 25,554 | 25,554 |

On **166**, the ordinary output cursor is already 733 bytes beyond the page-entry allowance. Settlement has moved it back 746 bytes. That leaves 13 bytes to spare. Seventeen more codes are consumed before the check fails.

On **381**, the page starts with 65 bytes to spare. After word 25 the extra space needed is exactly 65 bytes. Equality is allowed. After word 26 it is 205 bytes. Evacuation now includes the other 230 codes on this page. Waiting until the next page misses all 230.

No single block in the corpus separates all three definitions. Of the 27,028 possible pairs, 100 do. **166 and 381 are the only pair that also catches all five simplifications we tried**, including using the final size change, losing the sign of a contraction and changing the strict comparison. They make a useful first check for a new implementation. They were selected from this corpus, so keep the full replay for validation.

## How much information is needed to calculate it?

For each page imagine keeping a running account of how much extra space has been consumed relative to the 16 bytes allowed per code. The first time that amount exceeds the available room is what matters. A word that fails to set a new high cannot be the first one over the limit.

The replay therefore kept only the **positions and heights of successive record highs** within a page. On block 381 they are (25, 65), (26, 205) and (27, 352). Keeping only the maximum would evacuate one code too late. Across all 233 blocks the smaller description reproduced all 699 counts in the previous ledger and their crossing pages. Keeping just the maximum gave 18 wrong plain counts.

This does not mean the decoder should store another array. If the available room is known, an agent can stop at the first crossing. If several candidate implementations will arrive with different amounts of room, the same short list can answer all of them. Settlement still needs information about the actual runs.

## What to change in the research workflow

- **At measurement**, have the counting routine attach the policy, input identity, unit and definition version. Preserve whether the number was measured, simulated or inferred.
- **At pricing**, check compatibility before consuming the count. The experiment rejected all 699 cross-policy substitutions, even though 649 pairs happened to agree numerically. Keep deliberate comparisons available.
- **At review**, ask for the first page and word where decisions differ. A full access trace is unnecessary to explain this particular difference.

I would implement the label check first. The page calculation earns its place if we repeatedly price different incoming cursor positions against the same words. The [technical account](investigation.md) distinguishes those two uses, gives the minimality argument and documents the limits of the evidence.

This is a journal experiment. It leaves the production decoder and planner unchanged. No physical benchmarking was performed.

## Storage and work at a handoff

[What has happened by the time the tour switches?](../2026-12-29-tour-observations/README.md) derives both summaries from the same ordered computation, checks Gordon’s laws and tests which observations must stay coupled on the 233 Open blocks.
