# Release significance and hill climbing

30 November 2026. Record of the outside review of release cadence, requested by the maintainer in the ChatGPT conversation. Source: the maintainer's observations of the release-scaling plots and the following response, preserved in full. The subsequent owner direction was: “Put this verbatim into a journal entry (your last message) and then make a work task that will remedy it structurally for the swarm mechanism, then tell me when done”.

The rendered cards and diagrams are transcribed as Markdown text, preserving their displayed words and branches rather than including screenshots (docs/team/EXTERNAL-DIAGRAMS.md). The last sentence reflects the state at the time of the response, before this registration. The proposed remedy is registered in [significant-release-initiation](../../frontier/claims/significant-release-initiation.toml); it is not an already-operative policy or a new frozen adoption threshold.

---

I think you're identifying a genuine problem with the swarm's regulatory mechanism, rather than fussing over version numbers. **The release cadence is part of the scientific instrumentation of mibz2.** Each release should represent a discernible advance along the performance frontier, not simply another occasion on which the software passed its tests.

I've read the changelog, the release runbook and the recent changes to the frontier's release-pressure mechanism. There is a fairly clear explanation for what you're seeing.

## 1. The last two releases really are flat on Wikidata

Your visual reading of the plots is supported by the statistical analysis in the repository itself.

| Release transition | What the scaling evidence shows |
|---|---|
| 0.5.17 → 0.5.18 | Genuine improvement: +3.9% at 8T and +4.1% at 10T |
| 0.5.18 → 0.5.19 | Some apparent changes, though attribution needs care |
| 0.5.19 → 0.5.20 | Modest changes, including the upper-thread regime |
| 0.5.20 → 0.5.21 | No statistically significant wall or CPU improvement at any thread count |
| 0.5.21 → 0.5.22 | No statistically significant wall or CPU improvement at any thread count |

Sources: [release attribution ledger](https://github.com/lmmx/mibz2/blob/master/docs/journal/release-attribution.md) and [changelog](https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md).

In particular, the changelog explicitly describes both of the last two release-scaling runs as **flat at every count, on wall and on CPU**. So this is not merely an issue with how the chart is drawn.

However, there are genuine improvements elsewhere that the chart is not showing.

## 2. What actually justified those releases?

**0.5.19**

**Python compatibility and output delivery**

Added streaming `BZ2Decompressor`, native text mode and direct buffer decoding. Python Wikidata `read()` CPU fell by 11.9%, with peak RSS falling from 621 to 435 MiB in container measurements.

Justifiable as a functional release, not a core decoder milestone.

---

**0.5.20**

**Faster Huffman scanner**

Serial scanning improved by 6.2% on Wikidata and 10.3% on text. Whole-decoder i9 improvements were much smaller: 2.3% on Wikidata at 2T and 2.6% on text at 1T.

Useful architectural groundwork. The apparent plateau improvement is not statistically established by the release-scaling run.

---

**0.5.21**

**Symbol-buffer reuse across streams**

CPU reductions of 6.2–16.9% on multistream inputs under a particular allocator configuration. No detectable gain on the standard release benchmarks.

The strongest candidate for something that should have accumulated into a later release.

---

**0.5.22**

**Two-load AVX2 RLE1 kernel**

RLE1 stage time reduced by 45.1% in its adoption benchmark. Text at 1T improved by 6.8% on the physical i9, with a narrow confidence interval. Wikidata scaling remained flat.

A real performance improvement, just not where the principal scaling chart measures it.

Having checked the full results, even 0.5.19 and 0.5.20 have no statistically established wall-time gain in their post-release Wikidata scaling runs.

So I wouldn't conclude that the project has stopped making progress. But **its core Wikidata scaling performance has effectively plateaued across four consecutive releases.** That is important information.

## 3. I've found the underlying regulatory problem

The recent introduction of persistent release completion pressure in [#1341](https://github.com/lmmx/mibz2/pull/1341) has created an overly eager feedback loop.

The [actual frontier implementation](https://github.com/lmmx/mibz2/blob/master/frontier/tools/frontier.py#L2909-L2926) treats the existence of any unreleased default-path software commit as grounds for opening a P1 release claim.

The physical i9 preflight then tests for the *absence of regressions*, not the presence of significant gains.

*Current regulatory loop*

```text
Accepted decoder improvement
            ↓
Automatic P1 release pressure
            ↓
Regression gate passes
No deterioration detected
            ↓
Publish another version
```

The mechanism is effectively conflating three different propositions:

- This change is worth integrating.
- This software is safe to release.
- This release is worth making now.

The third is not implied by the first two.

Furthermore, because release completion is P1, every minor optimisation can divert workstation capacity and research attention into recalibration, preflight, publication, scaling measurements and crossover experiments. That's a genuine opportunity cost.

## 4. How I would correct it without inhibiting releases

I would introduce **release significance as a condition of release pressure**, rather than weakening release pressure itself.

*Proposed regulatory loop*

```text
Independently validated improvements merge freely
                        ↓
Accumulate unreleased improvements
                        ↓
Is there a salient release-level advance?
       No                           Yes
       ↓                             ↓
Continue research and          P1 release completion
accumulate gains                     ↓
       ↻                       Existing gates, then publish
```

There is already a sensible precedent in your own repository: [RELEASING §5b](https://github.com/lmmx/mibz2/blob/master/docs/RELEASING.md#5b-attribution-only-when-a-step-clears-the-bar) uses a statistically supported 3% improvement as the threshold of an interpretable release-scaling advance.

I would use that as guidance, not an inflexible universal gate.

| Evidence | Release treatment |
|---|---|
| Material end-to-end throughput improvement | Release |
| Several small gains that collectively become material | Release |
| Significant memory reduction without throughput loss | Release |
| Substantial improvement on another representative corpus | Release, explicitly identify the corpus |
| Urgent correctness fix or meaningful API change | Release independently of performance |
| Small isolated kernel improvement without material end-to-end benefit | Merge and accumulate |
| Internal swarm tooling improvements | No decoder release required |

No fixed waiting period, no additional routine owner approval, and no relaxation of the existing regression gates.

## 5. Preserve the salience of the performance history

I would also distinguish between the ordinary version history and the **performance milestone history** on the website.

Every release remains visible and auditable. But the performance milestone view would highlight substantial improvements, with direct paired comparisons against the preceding milestone. Off-Wikidata gains could have their own equally visible evidence rather than disappearing into the changelog.

This would preserve your ability to see the direction and magnitude of progress, even when functional or maintenance releases intervene.

## 6. Why this matters for the hill climbing

You're effectively using released versions as landmarks in the exploration of a performance landscape.

If those landmarks become too densely spaced relative to the magnitude of improvement, you lose the signal. The agents also risk optimising for the completion of release cycles rather than the displacement of the performance frontier.

That is particularly undesirable now that you're scaling up to 20-peer swarms. Increased research capacity should translate into greater discovery and implementation capacity, not merely greater release frequency.

**Keep integration eager, keep release completion eager, but make release initiation discerning.**

That is the distinction I'd encode into the swarm's shared state. It preserves the autonomous momentum you've worked to establish while restoring the significance of a release.

I haven't modified the repository. The 3% significance guideline and the separate milestone view are proposed refinements, not existing release requirements.
