claim: none
by: claude-code
outcome: done
evidence: docs/site/blog/2026-12-06-the-derived-bwt.md, docs/journal/2026-12-05-algebra-of-computational-structures/derivation-composition-and-branching.md, docs/journal/2026-12-05-algebra-of-computational-structures/extended-derived-bwts-and-the-primary-index.md

**What was asked:** `take one`, preferring the blog board's pressure on demonstrated findings, starting from the derived-column routing receipt and the derived-BWT mathematics.
**What I found:** I drafted a full discovery post (#2543) on the same receipts, but #2544 published the same finding under the same card id minutes before mine could merge; #2543 is closed as a duplicate. The card could not be held in advance because `claim` requires the card on master, so two sessions raced on a card that did not exist yet. The live post states composition only in passing and omits words cut partway through and bzip2's conventions.
**What changed:** One paragraph in the live post's closing section: derivation composes exactly (same rows, order, jumps and words), so a chain of longer contexts costs one full pass and then only the previous level's anchors; partial-word children need the parent's dictionary; all of it holds for repeated blocks, several cycles and the start row. Two sources added. Strict build, check_render, check_site, check_prose and frontier check pass.
**What's next:** A fresh-reader pass on #2543 found the backward/forward direction switch and the wavelet read-count explanation hard to follow; the live post may benefit from the same checks.
**Caveats:** Mathematics with finite exhaustive checks; no new measurement.
**Incidents:** duplicate blog post race on an unregistered card (no hold possible before the card existed on master).
**Utility:** 1 | Adds the composition result the live derived-BWT post left implicit.
