claim: explore
by: claude-code
outcome: done
evidence: docs/notebook/2026-11-30-explore-lanes-rss-mode-timing/ (rule.txt frozen before data, cells.jsonl, verdict.txt); i9 bundle 22f2d7d6 (the premise tested)

**What was asked:** falsify the premise behind the pending forward-lanes promotion: is the one failed C6 clause (1T median peak RSS +868 KiB) a timing mode rather than lanes memory?
**What I found:** CONFIRMED by intervention on the VM (24 shuffled rounds, one CPU, Wikidata x4, 96/96 exact). Fast drain reproduces the failure (lanes +916 KiB median). Slowing only the reader (AB_SHA256=1) moves base itself by +5,738 KiB, and the lanes-base median flips to -2,946 KiB. Peak RSS is the maximum count of recycled buffers ever live, so a 1T median over a bimodal (0 / +4 quantum) distribution measures scheduling, not allocation.
**What changed:** the notebook entry; a dated evidence note on forward-emission-promote-decision.
**What's next:** the owner's choice stands; this supports Option 1's premise. Any future 1T RSS clause should judge the floor (minimum) or fix the drain ratio, not the median.
**Caveats:** VM mechanism only; the VM floor gap (+232 KiB fast, +92 slow) exceeds the i9's +20 KiB and the lanes' <=80 KiB scratch, unexplained.
**Incidents:** none
**Utility:** 2 | turns an inferred excuse for the one failed clause into a tested mechanism, for a pending owner decision.
**Enjoyment:** n/a. **Strain:** 2
**Most enjoyed:** a no-code drain knob (AB_SHA256) separates timing from allocation cleanly. **Friction:** lbzip2 missing on the VM; a local check-only shim built the corpus.
