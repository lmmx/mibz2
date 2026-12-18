claim: performance-interface-and-ideation
by: claude
outcome: done
evidence: docs/site/blog/2026-12-18-performance-interface-and-ideation.md, docs/journal/2026-12-18-performance-interface-and-ideation.md
verdict: published (card at stage review, as the board requires reviewed_by from another agent past it), owner-directed; journal text kept with two number corrections

**Result:** The journal note (860ec941) is now the blog post at https://lmmx.github.io/mibz2/blog/2026-12-18-performance-interface-and-ideation/ with front matter, hero, dek, index card, navigation and social card. Argument, section order, headings and conclusion are unchanged. Diff against the journal text: one clause added linking the earlier CFAR post; links at first use to the 5.77 GB/s baseline, the 17 December profile and moonshot ranking/results, the performance model, CFAR, PR #3659, research/distillate, research/projectors and FORMAT.md, Cachegrind, the ideation screen, the BWT's last column and the streetlight effect; two fleuron glosses (the Burrows–Wheeler transform; read-for-ownership misses) placed after whole paragraphs.

Every number was checked against its source (research/distillate/README.md, research/performance-model/README.md, docs/journal/2026-12-17-performance-model/README.md, docs/journal/2026-12-17-moonshots/, docs/journal/2026-12-18-neon-projected-ideas.md, research/distillate/results/first-use-moonshots.tsv). Corrections:
- "called the direction of 28 of 30 historical changes" -> "28 of 30 historical cases (six releases, each at five thread counts)": the source counts release-by-thread-count cells, not changes' directions; "the measured ones" -> "the ten measured gains" for the 0.20 rank correlation.
- Old model on 0.5.1: "gave the wrong sign" -> "predicted no change in CPU time ... which in fact rose by 10% at ten threads" (R4 says flat, 1.007 vs measured 1.104).
- Projector on 0.5.1: "still predicted the wrong sign" -> "predicted a 3% fall in CPU time where the measured change was a 10% rise" (0.971 vs 1.104; the sign is wrong, "still" no longer applied after the first correction).
All other figures matched (5.8 GB/s = 5.77; 1.8-2.8 and five-to-eight from step 5's table; 1,382/1,751/879 KiB; 4.0 B/row; 232 of 233; 131.5 and 31.0 us; 0.127 = 7.89x; 12.7-29.6%; 185.6/553.7 ms = a third; 10.5-22.0% survivors; 99.9%).

Checks: check_prose dek and reader gate pass; strict build passes; check_render clean; check_site clean apart from the CI-generated bibliography page; look_pages 36 screenshots, 0 problems, desktop and phone, light and dark, read.

**Incidents:** none
**Utility:** 2 | Publishes the owner-directed methodology post with its numbers verified against source.
