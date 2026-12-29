claim: open-kernel-at-low-thread-counts
by: claude-code
outcome: done
verdict: post-updated
evidence: [release-scaling readback](2026-12-25-release-0-5-37-scaling-readback.md), [low-thread i9 readback](2026-12-24-low-thread-worker-only-i9-readback.md), CHANGELOG sections 0.5.28, 0.5.30 and 0.5.37

# Open Returns says where the kernel runs now, and the 0.5.37 reader review

The post gains a dated update on the thread counts below 8, with a pointer from the sentence that said nothing changes there. Each figure is a ratio against the decoder just before it on Wikidata x1 and the i9: 0.74 at 1 thread (release check), 0.65 at 5, 0.61 at 2 on the released tags, 0.52 at 3 in the test of #4028. The post states the text cost and the flagged `pattern` result, and says the 3 and 5 thread cells are unrepeated elsewhere. The card is done.

**Release-reader review (RELEASING section 6a).** A modest release: one substantial gain at two thread counts, and two small retunes.

- *What's new?* On the i9-10900K, `BzReader::parallel` decodes one Wikidata copy in 0.58 of 0.5.36's time at 2 threads and 0.52 at 3, with 0.54 and 0.44 of its peak memory. At exactly 10 pinned and exactly 12 unpinned threads on a ten-core machine it runs one worker fewer.
- *How?* The Open kernel, which decodes a run-heavy block from about a tenth of its rows, already served the streaming reader's workers at 4 to 7 threads. It now serves them at 2 and 3 as well. No new mechanism.
- *What does it cost?* Text at 2 threads takes about 1.5% longer. CI flagged `pattern` at 4 threads as 5.1% slower (0.6% to 9.8%) on #4028, accepted by Louis for that change alone. One Wikidata copy at 12 threads is unresolved: 1.06 (0.998 to 1.128) in the preflight, 0.99 (0.92 to 1.06) in release scaling.

| page | disposition |
|---|---|
| Open Returns (19 November) | explains the kernel, but says it does not run below 8 threads, which was true of 0.5.7. Updated here |
| Rightsizing workers (17 November) | already explains why fewer workers can be faster; no change |

No new post.

incidents: none
