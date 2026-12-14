# 2026-12-14: 0.5.26 release review — Wikidata gains and text regressions

Recorded at the owner's request for the release custodian's subsequent intervention and durable performance-policy review. The review below reproduces the ChatGPT check-in at 13:58 GMT; its interactive performance chart is represented as a Markdown table with the same labels and values. It is a historical review, not a change to a frozen verdict or the publication gate.

## Owner response

> To me wikidata is relatively more important than text and the results show a disproportionately outsized gain on wikidata vs text there, so I would definitely propose to secure the gains there rather than gate it as a regression. In fact as you say you phrase it well. Write your response verbatim to the journal as a release review and then we will direct the release custodian to produce an appropriate intervention as well as durable policy change

---

# mibz2 check-in — 13:58 GMT

**Significant setback. 0.5.26 has not shipped, and all three optimisations have encountered performance regression gates. The release is awaiting your decision.**

## Release progress

| Optimisation | Status |
|---|---|
| Pinned-4 lazy retune | Failed · reverted |
| Whole-output first-touch | Merged · release gate failed |
| Whole-block pool + OSF | Blocked · unmerged |
| 0.5.26 publication | Awaiting owner decision |

## Benchmark results

All the physical measurements have now returned.

| Optimisation | Wikidata throughput gain | Text wall-time regression |
|---|---:|---:|
| Pinned-4 retune | **+49.2%** | +3.2% |
| First-touch, 8–20T | **~+28.2%** | +1.4–3.3% |
| Whole-block pool, 10–20T | **+6.2%** | +13.8–15.8% |

These are newly measured production-candidate results, not the earlier research estimates.

The frustrating part is that all three deliver genuine Wikidata gains, but the text corpus has blocked every one of them under the existing performance policy.

## Actual performance

Wikidata · whole-output production benchmark · relative throughput

| | Relative throughput |
|---|---:|
| 0.5.25 baseline | **100.0%** |
| Pool production candidate | **106.2%** |
| First-touch production candidate | **127.5%** |

First-touch is substantially more successful than the current pool port. It saves approximately **25 milliseconds per Wikidata decode**, at the cost of just 0.3–0.6 milliseconds on small text inputs.

The pool's serial output copying consumed much of its research advantage, exactly the issue we discussed this morning.

## Completed milestones

- [11:17 — First-touch merged](https://github.com/lmmx/mibz2/pull/3294)
- [11:38 — Pool regression confirmed](https://github.com/lmmx/mibz2/pull/3330)
- [12:46 — Pinned-4 retune reverted](https://github.com/lmmx/mibz2/pull/3334)
- [12:49 — First-touch release failure recorded](https://github.com/lmmx/mibz2/pull/3335)

## Release ETA

Current release status

Blocked since 12:49

The release holder has offered three options:

| Option | Consequence |
|---|---|
| Authorise a first-touch performance exception | Resume release validation |
| Repair with size-aware dispatch | Another 1.5–2 hours estimated |
| Defer | No release today unless work resumes |

**My recommendation is to authorise the first-touch trade-off and revisit the performance policy itself.** Blocking a 27–30% throughput improvement over half a millisecond on small text inputs seems disproportionate.

We have spent the morning discovering substantial performance improvements, but the absolute prohibition on primary regressions is now preventing any of them from reaching users.
