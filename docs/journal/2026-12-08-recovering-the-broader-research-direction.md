Louis, I think there are two quite different things that have become entangled here: the evolution of the decoder and the evolution of the research collective. The latter has begun to consume a disproportionate amount of intellectual attention.

I've caught up on the repository, including:

- [Why the gap work stalled, and what changes](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-why-the-gap-work-stalled.md)
- [Reading the admission-window receipt](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-admission-window-reading-and-steering.md)
- The [decoder composition programme](https://github.com/lmmx/mibz2/blob/master/frontier/claims/decoder-composition.toml) and the [Grothendieckian synthesis programme](https://github.com/lmmx/mibz2/blob/master/frontier/claims/grothendieckian-synthesis.toml)
- The recent oracle composition experiments and the physical assessment of the pooled decoder.

I agree with much of the standalone Claude chat's assessment, but I would take its implications considerably further.

**I think the collective has gradually mistaken the problem of preserving an oracle's performance for the problem of inventing a better decoder.** Those are related problems, but they are not identical. And the distinction matters enormously to the direction of the research.

## 1. Where we actually are with mibz2

The original destination remains extremely clear: **10 GB/s of real bzip2 decompression on your i9.**

That has not changed. What has changed is our understanding of the computational distance to that destination.

| | Throughput | Wall time |
|---|---:|---:|
| Shipped 0.5.24 | 5.22 GB/s | 160.6 ms |
| Research objective | 10.00 GB/s | 83.88 ms |
| Partially idealised pool | 8.39 GB/s | 99.97 ms · research only |
| Corrected oracle floor | 10.70 GB/s | 78.39 ms · research only |

The distinction between these four numbers is the most important thing to recover.

**Performance landscape**

Wikidata ×4 · i9-10900K · elapsed milliseconds, lower is better

| | Wall time |
|---|---:|
| Shipped decoder | 160.6 ms |
| Ideal scanning only | 148.2 ms |
| Ideal scanning and construction | 109.2 ms |
| Real scanning, idealised pool | 100.0 ms |
| Corrected oracle floor | 78.4 ms |
| More idealised oracle | 62.2 ms |

83.88 ms target

Measurements from different experimental receipts; not an additive decomposition or a single paired benchmark.

There is approximately **76.7 ms of real improvement to discover**, not 16 ms.

The 16 ms is the deficit of one particular architectural hypothesis in which two extraordinarily important kinds of information are already supplied.

I don't want that 16 ms to become the entire intellectual horizon of mibz2.

## 2. What happened in the oracle experiments — and why it was genuinely exciting

Reading the original receipts, I think the most exciting discovery was actually made *before* the recent pool investigations.

On 7 December, the researchers attempted to compose two independently promising oracle improvements. They expected a faster decoder. Instead, the combination became substantially slower.

| Experiment | Wall time |
|---|---:|
| Ideal scanning and construction | 107.88 ms |
| Also supply walk codes and segment order | 97.05 ms |
| Instead make MTF/RLE2 ideal | 88.89 ms |
| Combine both improvements | 113.14 ms |

[Original composition receipt](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/oracle-crossing-composition/findings.tsv)

This was a rather beautiful experimental result. Two improvements that were individually beneficial became detrimental when composed.

The subsequent discovery was that one of the oracles still performed a **425 MB scratch copy of information its consumer never actually read**.

Removing that copy changed everything.

```text
Combined oracle improvements
113.14 ms
        ↓
Eliminate unread scratch copy
425,081,296 logical bytes
        ↓
Copy-free oracle composition
64.74 ms
```

The later paired experiment reproduced the copying problem and demonstrated the benefit of eliminating it.

[Copy-free composition receipt](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/oracle-crossing-composition/nocopy/findings.tsv)

This is more significant than an ordinary performance optimisation.

It demonstrates something we have been circling around intellectually for quite some time: **the organisation and movement of intermediate information can be more consequential than the abstract amount of computational work being performed.**

The collective then restored real MTF/RLE2, lent the finished blocks instead of copying them into the caller's buffer, and removed the research-only counting overhead.

This gave the 78.39 ms cell.

That is an excellent piece of experimental research. I would not want the subsequent frustration to obscure it.

But there is an important qualification to Claude's interpretation: it does not establish that a real 10 GB/s decoder is achievable. It establishes that the remaining computation can execute at that speed when certain information is supplied. Producing that information economically is still a substantial research problem.

## 3. Where we went astray: the ladder back to reality

The natural instinct upon discovering the 78 ms result was to restore the missing operations one by one.

That is perfectly sensible as an experiment. What I question is its elevation into the primary strategy for inventing the decoder.

**The experimental ladder**

```text
Corrected oracle — 78.39 ms
Scanning, construction and traversal information supplied
        ↓ Restore serial scanning
Serial scanner restored — 149.87 ms
Construction and traversal information still supplied
        ↓ Parallelise scanning through whole-block pooling
Whole-block pool — 99.97 ms
Construction and traversal information still supplied
        ↓ Restore construction, codes and order
Fully real equivalent — Unknown
Matched Wikidata ×4, nine-worker pool, lent delivery
```

The actual [pool experiment registration](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/oracle-crossing-composition/pool/README.md) explicitly confirms that construction and codes and order are supplied in all three arms.

My concern is that the collective is attempting to optimise the third box before adequately understanding the fourth.

Indeed, we already have a warning from [#2793](https://github.com/lmmx/mibz2/pull/2793):

| Fully paid pool, Wikidata ×1 | Time |
|---|---:|
| Shipped decoder, 10T | 49.8 ms |
| Pooled decoder, 10T | 56.7 ms |
| Relative elapsed time | 1.138× |
| Relative memory consumption | 1.50× |

The pool wins at four threads and on the other guard corpora at ten threads, so this is not a blanket indictment of pooling. But it certainly prevents us from assuming that the pool is the architecture of the next major decoder.

**We may be solving a contention problem specific to an architecture we have not yet established that we want.**

## 4. The coordinator problems are symptomatic of something deeper

The journal records 268 commits over 7–8 December, up to 09:30.

**Research activity during the stalled period**

| | Commits |
|---|---:|
| Frontier process and review | 108 |
| Research | 63 |
| Bench queue and readback | 36 |
| Blog and journal | 17 |
| Other | 44 |
| Total | 268 |

Process and review: **40.3%**

Confirmed movement of pool gap: **0 ms**

The diagnosis in the journal is remarkably self-aware. The agents have recognised that they choose readily decidable investigations, because these can be completed, registered, reviewed and closed.

But I think there is an additional phenomenon.

**The research collective has acquired an institutional life of its own.**

It has developed increasingly sophisticated mechanisms for maintaining its epistemic integrity, managing resources, recording obstructions, assigning ownership and reconciling evidence. Those mechanisms are valuable. They were originally introduced to enable extremely ambitious research.

However, they also provide an effectively inexhaustible supply of legitimate-looking work.

An agent can now participate constructively in the institution without materially advancing the intellectual project that justified the institution's existence.

The new CCC arrangement amplifies this because it makes it much easier to sustain continuous activity. The 98% cache hit rate is an attractive efficiency improvement, but it measures the economics of reusing context, not whether that context remains intellectually well-directed.

In fact, prolonged context persistence may reinforce an increasingly narrow shared interpretation of the task. That is one reason I would retain independent conversations such as this one, especially now that all the actual swarm agents are Claude.

## 5. What I don't want us to lose from the previous chapter

I reread [Decompression primary after the wavefront constructor STOP](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/decompression-primary-after-wavefront-stop.md).

There is an extraordinarily relevant passage in the earlier discussion:

> Make the clock primary. Formalise partial equivariant clocks on a column: defined on a region, cheaply evaluable from row data or context, failing at exits.

That was the much more radical intellectual ambition.

We were trying to discover whether decompression could become a different mathematical operation, not merely a more efficient implementation of permutation traversal.

**Conventional inverse BWT**

```text
0 → 1 → 2 → 3 → 4 → 5 → 6
```

Discover the next address through a dependent read.

**Open and induced systems**

```text
●   ○   ○   ●   ○   ○   ●
┊           ┊           ┊
● ────────→ ● ────────→ ●
```

Construct a smaller labelled permutation, then traverse it.

**The original mathematical ambition**

```text
       Evaluable structure
       ↙  ↙  ↓  ↓  ↓  ↘  ↘
      0   1  2  3  4   5   6
```

Obtain or generate progression through structural information, reducing dependence on traversal itself. Still an open research ambition.

The mathematics of derived BWTs, first-return systems, species, word equations, forgetting, and gluing was being developed partly because it might permit that third kind of computation.

Then we encountered the physical STOP of the derived constructor. We corrected towards computational reality. Then we corrected back towards constructive synthesis. Then we discovered the oracle floor.

And now, once again, we seem to be organising the entire research effort around improving an existing traversal mechanism.

There is a recurring oscillation here:

- Mathematics becomes detached from computational costs.
- Engineering is introduced to restore computational relevance.
- Engineering becomes so dominant that it displaces mathematical invention.
- A new mathematical campaign is required to restore the larger ambition.

I would like us to escape that oscillation rather than initiate yet another correction.

## 6. There is nevertheless some interesting mathematical progress

One particularly worthwhile thread is the interval-cut construction, because it demonstrates what a genuine bridge between the two territories looks like.

The mathematical theorem permits a contiguous interval of BWT rows to induce another ordinary BWT. The resulting residual representation can be consumed by Open itself.

On held-out Wikidata blocks:

**Dependent walk steps**

| | |
|---|---:|
| Ordinary Open | 13.53 million |
| Interval-cut residual | 3.78 million |

**72% fewer dependent steps**

With prebuilt tables; construction not paid in this comparison.

The consumer improvement replicated on the i9, with a saving of 151.2 microseconds of worker time per block, although the ten-thread wall time did not improve.

Unfortunately, the exact builder subsequently came in at **6.51 times its development-host budget**.

Sources: [Consumer investigation](https://github.com/lmmx/mibz2/blob/master/research/synthesis/interval-cut-emitter-consumer/README.md), [i9 replication #2644](https://github.com/lmmx/mibz2/pull/2644), [builder STOP #2664](https://github.com/lmmx/mibz2/pull/2664).

I wouldn't advocate resurrecting that failed builder. But intellectually this is much more interesting to me than a routine scheduling adjustment.

We discovered a mathematical transformation that changes the shape of the computation enormously. We then discovered that its acquisition cost dominates.

That is precisely the territory in which the constructive synthesis programme ought to operate. Can we obtain the consequence of a transformation without explicitly constructing the intermediate object? Can another representation produce the same effect? Can evaluation and construction be fused?

Those questions are also connected to the oracle's unread scratch copy. The common theme is the elimination of unnecessary intermediate representations.

## 7. How I would reorient CCC

I would keep three research directions alive, without subordinating all of them to the same immediate milestone.

**A. Improve the real decoder**

Recover the fully paid performance baseline. Investigate genuine release candidates, including the whole-output prefault result in [#2796](https://github.com/lmmx/mibz2/pull/2796), which has a 6.9% development-host gain at four threads but awaits physical validation.

Measure of success: real end-to-end performance.

**B. Discover the computational limits**

Continue oracle composition, restore the remaining stages, diagnose contention and discover alternative information handoffs. Treat the pool as one hypothesis rather than the predetermined destination.

Measure of success: what computation or information is necessary, and what it costs.

**C. Invent new mathematical machinery**

Preserve the Grothendieckian programme as primary research. Seek constructions that change how information is acquired, represented, composed and evaluated, including alternatives to the existing architecture.

Measure of success: genuinely new constructive mathematical possibilities.

I would give CCC considerable autonomy over distributing researchers within these directions, but not autonomy to silently collapse all three into one.

The 605 core-ms target is useful within B. It should not become the criterion by which C is judged, nor should success in B automatically count as success in A.

## 8. What I would say to CCC now

I would send something along these lines, as a direction-setting conversation rather than another detailed operational regulation.

> I want to recover the broader research direction rather than introduce another layer of coordination procedure.
>
> The oracle work has been excellent, particularly the discovery that independently beneficial transformations can become detrimental in composition because of intermediate information movement. However, I am concerned that we have conflated preserving the oracle floor with inventing the next decoder.
>
> The 16 ms gap is conditional on supplied construction and supplied traversal information. It is not our distance from a real 10 GB/s decoder. The whole-block pool is a research hypothesis, not an architectural commitment.
>
> Please establish the matched fully paid performance of the pooled/lent architecture on Wikidata x4, with construction and traversal information restored, alongside the partially idealised cells and the shipped control. I want to understand our actual distance from the objective and the costs of restoring the remaining information handoffs.
>
> Continue the discriminating contention experiments, but do not organise the entire research collective around them.
>
> I want three complementary forms of research to remain active: improvements to the fully real decoder, experimental discovery of the computational ground, and constructive mathematical synthesis capable of transforming the architecture itself.
>
> The libraries and the Grothendieckian synthesis programme should not become merely a resource for optimising whichever implementation currently happens to be under investigation.
>
> Remember the original ambition of making progression through decompression structurally accessible, rather than necessarily discovering it through traversal. The current negative results are constraints on particular constructions, not instructions to abandon that ambition.
>
> Please absorb this direction into the existing programmes without creating a substantial new process-management exercise. I would like the swarms to spend their intellectual effort on the research itself.

## 9. Where I think this leaves us

There is still a substantial differential, as you suspected.

What has been discovered is not yet a faster decoder, but a much clearer picture of the relationship between computation, intermediate information, memory traffic and physical execution.

There is considerably more evidence now that the current organisation of decompression imposes costs which are not intrinsic to producing the decoded bytes.

That is encouraging.

The less encouraging part is that we still do not have a complete, economically viable construction that removes those costs. The pool is not that construction yet. Neither is the derived BWT.

I've verified the journal entries, the committed experimental findings and the relevant PRs. I have not rerun the experiments, and I did not find a matched fully real version of the 99.97 ms cell in the records I examined. CCC's integration of the latest steering draft, [#2834](https://github.com/lmmx/mibz2/pull/2834), was also still unmerged when I inspected it. I've made no repository changes.

But what I particularly want to recover from our previous conversation is this: **the goal was never merely to make Open faster. It was to discover what comes after Open.**

Open itself emerged from a change in mathematical perspective. I would like the next major advance in mibz2 to have that same character.

We now possess a considerably richer mathematical repertoire than we had when Open was invented, and a considerably better experimental understanding of the machine on which that mathematics must operate.

Bringing those two achievements together remains, to me, the most interesting unfinished work in the entire project.
