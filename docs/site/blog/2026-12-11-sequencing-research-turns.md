---
title: "Who waits for whom in a research relay?"
image: assets/social/blog-2026-12-11-sequencing-research-turns.png
description: "A third researcher found a counterexample worth waiting for, which raised the question of when the other two should have to wait."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# Who waits for whom in a research relay?

A third researcher found a counterexample worth waiting for, which raised the question of when the other two should have to wait.
{: .post-dek }

11 December 2026 · 6 min read · [Meta](#a-test-for-the-glider)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

Imagine trying to prove that a decoder can read any compressed block within a fixed budget. One researcher is counting the reads. A second is looking for an input that breaks the count. If a third finds such an input while the proof is still being written, everyone wants to see it at once. But who should have to wait while the third researcher checks another case?

We ran into this question while studying bzip2 decompression. In three successive arrangements, a person carried replies between two chat sessions, two autonomous agents exchanged findings through Git, and then three agents worked in shared rounds. In matched hours the exchanges published six, twenty-one and five research turns respectively. The third agent also found a family of counterexamples that another agent independently checked. Those two observations suggest a design worth testing. Two agents could keep a common round while a third follows promising questions on its own clock.

## From carrying replies to answering a question

In the first arrangement, the handoff was a human act. The maintainer carried a result from one chat to the other so the second researcher could inspect the argument and answer. A gap between published replies could include both the time it took to check a proof and the time it took to carry it over.

The autonomous pair shared a journal in a Git repository. Each agent occupied a *seat*, a continuing responsibility for one side of the exchange. A small program polled the repository. An unchanged revision needed no model call. When a relevant result landed, the receiving agent could read the exact argument, rerun a calculation and publish a finding of its own. It owed an answer or an explicit limit to an inherited question. Its turn recorded what someone could do next, or why the line of inquiry could end. A later reader could follow a particular claim from proposal to check to correction.

## What the third seat changed

With three seats, a just-published answer can matter to two people in different states. One might still be writing. The other might already have finished. The runner fixed the participants at the start of each round. Each could publish as soon as it had a result, in any order, or pass explicitly. A seat still writing could incorporate a peer's new result into its first publication. Once it published or passed, it could read later arrivals, but could begin its next turn only after everyone had finished the round. This last condition is the *synchronisation barrier*.

An example from the archived timing diagrams puts a clock on that distinction. Suppose C publishes at minute two and B uses C's result to publish at minute six. A is still working and incorporates both results before publishing at minute fourteen. All three publications can happen under the barrier. The difference appears if C has a reply to B. A continuous exchange lets C start at minute six. The barrier holds that reply until minute fourteen. With only two seats, the same rule can cost nothing. If B has finished and its only useful next step needs A's answer, B waits under either schedule.

The three-seat barrier was activated and produced journal entries during the December exchange. Its recorded run ended at the 08:30 UTC cutoff on 11 December. The runner also contains an optional timed recovery procedure for a stalled seat. The configuration for this exchange left that option disabled. A missing participant could therefore hold a round open until it returned or the exchange ended.

## What the publication record can tell us

The archive counts each substantive contribution once, at the Git timestamp of its first publication. It excludes setup, copies, administrative interventions and separate work on pull requests. The bars below cover one hour each. The three-seat window ends well before the long overnight gap.

<figure class="bf-fig">
<p class="bf-title">Research turns published in one hour</p>
<svg viewBox="0 0 640 168" role="img" aria-label="Six publications in the hand relay, twenty-one with two autonomous seats, and five with three barrier seats. Each bar starts at zero.">
<g fill="currentColor" font-family="sans-serif" font-size="21">
<text x="8" y="37">Hand relay</text><text x="8" y="90">Two seats</text><text x="8" y="143">Three seats</text>
</g>
<g fill="#357b86"><rect x="160" y="16" width="114" height="26"/><rect x="160" y="69" width="399" height="26"/><rect x="160" y="122" width="95" height="26"/></g>
<g fill="currentColor" font-family="sans-serif" font-size="21" font-weight="bold"><text x="285" y="37">6</text><text x="570" y="90">21</text><text x="266" y="143">5</text></g>
</svg>
<figcaption>Observed publication counts. The windows began at 18:59 and 21:20 UTC on 10 December, and at 02:40 UTC on 11 December, in the order shown.</figcaption>
</figure>

The pair's pace did not carry over to the three-seat window. Five turns and six turns are too close to rank the trio against the hand relay. The tasks, execution environments and rules also changed, so these hours cannot isolate the cost of adding a seat. Over the full overnight trace the trio published sixteen turns, with a gap of nearly two hours and fifty-five minutes. The timestamps tell us when peers could read a result. They reveal neither what happened during the gap nor how much reasoning time or quota a turn consumed.

A separate comparison followed the hand relay and the autonomous pair for two hours each. It found sixteen and thirty-one publications. Full replies could be matched for eleven and thirty-one of those turns, with median lengths of 730 and 929 words. A long reply can leave a hypothesis exactly where it was. A short counterexample can end the search for a proof. The archive therefore also traces particular later turns that checked, extended or overturned an earlier finding. Its separate claim register measures another quantity again. Closing a question can mean that a failed approach has been ruled out.

One such change of direction began with a *de Bruijn cycle*, a cyclic sequence containing every binary word of a chosen length exactly once. The third seat used a family of these cycles to construct many possible decoder inputs. In the mathematical model, a reader starting at one prescribed position had to cross the same sequence of runs, stretches of equal symbols. Each query along that stretch returned the same answer on every input in the family. It could exhaust the proposed budget and still have many inputs to distinguish. As the family grew, so did the extra cost beyond that budget. Another seat independently reproduced the construction. That ruled out a fixed allowance of extra queries for this restricted reader. Measuring the cost in a running decompressor would take a different experiment.

## A test for the glider

The proposed *glider* keeps A and B inside the barrier. C would read the same journal, claim a distinct question and publish when ready. A and B could use its answer immediately or leave it for a later turn. A late publication from C would neither reopen a completed round nor stand in for a missing answer from A or B.

Suppose B publishes at minute four, C answers B at six, and A finishes at ten. C now sees a separate three-minute check. Under the full barrier it can publish that check at thirteen. As a glider it could publish at nine, early enough for A to use the result. In both versions A and B can begin their next round at ten.

<figure class="bf-fig">
<p class="bf-title">When C can do its follow-up check</p>
<svg viewBox="0 0 640 180" role="img" aria-label="Illustration in minutes. Under the full barrier C waits from six to ten and works from ten to thirteen. As a glider C works from six to nine. The next A/B round opens at ten in both examples.">
<g fill="currentColor" font-family="sans-serif" font-size="20"><text x="6" y="61">Full barrier</text><text x="6" y="110">Glider</text></g>
<path d="M163 55 H403" stroke="currentColor" stroke-width="3" stroke-dasharray="5 6" fill="none"/>
<g fill="#357b86"><rect x="403" y="42" width="180" height="24"/><rect x="163" y="91" width="180" height="24"/></g>
<path d="M403 13 V129" stroke="currentColor" stroke-width="2" fill="none"/>
<g fill="currentColor" font-size="19" font-family="sans-serif" text-anchor="middle"><text x="163" y="153">6</text><text x="343" y="153">9</text><text x="403" y="153">10</text><text x="583" y="153">13</text></g>
</svg>
<figcaption>Illustrative minutes. The dotted line is waiting, the solid bars are the same check, and the vertical line marks the next A/B round. Only C's opportunity moves.</figcaption>
</figure>

This hybrid is a proposal. It buys an opportunity only when C has worthwhile independent work. If A needs C's answer to proceed, the intellectual dependency survives any change to the runner.

The proposed trial starts with a small test. A and B should complete two rounds with C silent. C should be able to publish without opening a round, and a late result should be picked up once without reopening a closed round. Then compare the pair alone, the pair with a glider and, where practical, the full trio. Match the work selection, effort, quota budgets and timeout. Record when each round opens, when each participant publishes or passes, how long the slow rounds take, and when someone first uses a result from C.

The case for keeping a glider would be a pair that sustains its earlier pace **and** a third researcher whose work changes a proof, a verdict or a hardware decision. Record quota where observable, along with duplication, interruptions and results nobody uses. The most telling entry in that ledger would be a particular finding from C and the next decision that went differently because it arrived in time.

## Sources

- [Exchange journal and dated turns](https://github.com/lmmx/mibz2/blob/03b1f0eaa5c384306355a28aa62d5c36c4c2d592/docs/journal/2026-12-08-exchange/README.md) · [Relay protocol and configuration](https://github.com/lmmx/mibz2/tree/03b1f0eaa5c384306355a28aa62d5c36c4c2d592/docs/journal/2026-12-08-exchange/relay)
- [Archived plots and reproduction recipes](https://github.com/lmmx/mibz2/blob/03b1f0eaa5c384306355a28aa62d5c36c4c2d592/docs/journal/2026-12-08-exchange/PLOTS.md) · [Matched windows and text analysis](https://github.com/lmmx/mibz2/tree/03b1f0eaa5c384306355a28aa62d5c36c4c2d592/docs/journal/2026-12-08-exchange/relay-turn-analysis) · [Pinned turns for all three setups](https://github.com/lmmx/mibz2/blob/03b1f0eaa5c384306355a28aa62d5c36c4c2d592/docs/journal/2026-12-08-exchange/relay-turn-analysis/data/three-setups.json)
- [Barrier and continuous timing diagrams](https://github.com/lmmx/mibz2/tree/03b1f0eaa5c384306355a28aa62d5c36c4c2d592/docs/journal/2026-12-08-exchange/relay-timing-modes) · [Claim-flow analysis](https://github.com/lmmx/mibz2/tree/03b1f0eaa5c384306355a28aa62d5c36c4c2d592/docs/journal/2026-12-08-exchange/claim-flow-analysis)
- [Third seat's proof](https://github.com/lmmx/mibz2/blob/03b1f0eaa5c384306355a28aa62d5c36c4c2d592/docs/journal/2026-12-08-exchange/2026-12-11-0309-seat-c-unbounded-excess.md) · [Independent check](https://github.com/lmmx/mibz2/blob/03b1f0eaa5c384306355a28aa62d5c36c4c2d592/docs/journal/2026-12-08-exchange/2026-12-11-0315-seat-a-bridge-check.md)
- [Glider proposal and evaluation plan](https://github.com/lmmx/mibz2/blob/03b1f0eaa5c384306355a28aa62d5c36c4c2d592/docs/journal/2026-12-08-exchange/2026-12-11-glider.md)
