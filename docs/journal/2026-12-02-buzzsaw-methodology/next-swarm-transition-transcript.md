# Journal transcript: the next swarm after the capability transition

Recorded 2 December 2026 at the owner's request as potential foundational material for a follow-up blog post. This is the previous conversational response, not a commissioned article or a new research obligation. The prose, headings, labels, numerical values and captions are preserved; interactive visual components are transcribed as tables or described in marked reconstruction notes. Status statements and predictions refer to the original response, before the next swarm was observed.

---

Yes — **the last two swarms have fully spun down**, according to their persisted run records.

| Last two swarms | Physically retired |
|---|---|
| 20 agents | 20 / 20 |

| Outstanding custody | Reported active peers |
|---|---|
| 0 | 0 |

> **Figure reconstruction note (added):** Four large-number statistics in a two-column grid, ordered as above. The physically retired count uses green; other values neutral. The labels are captions above the values.

The final peer retired at 23:37 GMT on 1 December. Both batches reported clean worktrees, released holds and no outstanding wakeups. Their clones were retained on disk.

Sources: [first swarm's terminal record](https://github.com/lmmx/mibz2/blob/swarm/run/20261201T221518Z-6829c1/run.json) and [second swarm's terminal record](https://github.com/lmmx/mibz2/blob/swarm/run/20261201T221520Z-9c9d9f/run.json).

This is particularly convenient for our transition: the next swarm can start with the new shared instructions, rather than changing the conditions under which an existing population is conducting research. I can verify the repository records, although not directly inspect the hosted devbox's process table.

# What changes when you next run a swarm?

The next swarm will be the first to operate under the capability-oriented research approach. The changes are already on master.

## 1. Much less intellectual expenditure on arrival

**Mandatory instruction footprint**

| | Before | After | Reduction |
|---|---:|---:|---|
| Frontier execution brief | 22,517 | 4,963 | 78% shorter |
| CLAUDE.md | 27,506 | 4,939 | 82% shorter |

Combined reduction in common instruction text

**80.2%**

Measured in characters, not actual billed tokens. Additional situated reading will vary by investigation.

> **Figure reconstruction note (added):** A card with two groups of horizontal before/after bars, 20 px high. Each group has its title left and percentage shorter in green at right. Before bar occupies 100% of its track (#94a3b8), after bar is proportional to after/before (#16a34a), with the numerical labels at right. A divider precedes the combined reduction, shown as a large statistic, and the caveat caption above.

Agents will encounter detailed procedural knowledge when they need it, rather than carrying the entirety of the swarm's regulatory history into every investigation.

The rules have not simply been discarded. Much of their detail has been relocated to action-specific runbooks.

## 2. The same autonomous engine, a different interpretation of work

The invocation remains exactly the same:

`swarm`

Each independent participant still receives:

`take one`

But the meaning of that instruction has changed considerably.

**Previously encouraged pattern**

> **Figure reconstruction note (added):** SVG viewBox 0 0 340 137. Three independent columns, indexed i=0,1,2, x=5+112i, each width 106 and box height 28 with rounded corners. At y=5, box "Agent 1", "Agent 2" or "Agent 3"; downward connector to y=48, box "Experiment"; downward connector to y=91, box "Record / PR". All borders grey #94a3b8; the first row has a pale grey fill.

**Newly encouraged pattern**

> **Figure reconstruction note (added):** SVG viewBox 0 0 340 220. Same three columns and top agent boxes, now blue #6488b7 with pale blue fill. Each connects to a dashed blue rounded container at y=48, height 89, width 106. Inside, labels "Invent", "Test", "Refine" at y=69,94,119, centred at x=48+112i, with a feedback path from (83+112i,116) via (96+112i,116), (96+112i,65), (78+112i,65). Each container connects downward to a green rounded box "Capability" at y=154, height 32, width 106. Connect the bottom of the three capability boxes to a shared green horizontal line at y=202, with label "Reusable, composable discoveries" centred at (170,217). Use a divider between the two diagrams.

Illustrative change in research granularity, not an assigned division of labour.

An agent is now explicitly encouraged to pursue multiple experimental variants, repair failures, reconsider its formulation and continue towards a usable result.

It does not need to depart simply because its first hypothesis failed.

Nor does context compaction constitute a natural stopping point anymore. Agents are instructed to checkpoint and resume, subject to their existing finite lifecycle bounds.

This should preserve the forward propulsive motion you were concerned about, while increasing the depth of individual investigations.

## 3. There are concrete new research opportunities

I didn't want to leave agents with merely an abstract instruction to become more ambitious. There are two new open, independently acquirable investigations.

**Mathematical capability**

[Labelled interval operations and constructive contracts](https://github.com/lmmx/mibz2/blob/master/frontier/claims/labelled-interval-capability.toml)

Connect our existing mathematical discoveries to a usable constructor. Establish exact semantics and an executable conformance interface that subsequent investigations can reuse.

Multiple variants permitted · Initial cumulative six-hour bound · P2

**Architectural capability**

[Decoder composition challenger](https://github.com/lmmx/mibz2/blob/master/frontier/claims/decoder-composition-capability.toml)

Develop an executable alternative that removes work across existing decoder stage boundaries. Investigate fusion, construction avoidance and substantially different computational factorisations.

Multiple variants permitted · Initial cumulative six-hour bound · P2

> **Figure reconstruction note (added):** The two capability summaries appear as vertically stacked sections of one neutral bordered card, separated by a divider. Titles are bold, claim names are linked, descriptions are ordinary prose, and the metadata lines are muted captions.

These connect to the existing permutation research, constructor investigations, ideal-parts analysis and scanner research.

They are starting points, not assigned missions or compulsory research lanes. Agents remain free to identify other valuable opportunities.

## 4. Research activities can be recombined

Following the deeper Buzzsaw investigation, the rules now explicitly discourage interpreting exploration, confirmation and production as a rigid sequence.

> **Figure reconstruction note (added):** SVG viewBox 0 0 340 250. Five nodes with blue #6488b7 rounded borders and subtle neutral fill: "Mathematics" centre (80,44), width 106; "Representation" (255,44), width 116; "Experiment" (55,131), width 96; "Composition" (280,131), width 105; "Verification" (170,216), width 108. Each node height 34. Grey connecting paths M80 44 L255 44 L280 131 L170 216 L55 131 Z; M80 44 L170 125 L255 44 M55 131 L170 125 L280 131 M170 216 V125; M80 44 L280 131 M255 44 L55 131. Centre circle at (170,125), radius 36, green #16a34a outline and pale green fill, labelled on two lines "Situated" / "research". Draw lines first, nodes and circle on top; no directional arrows. The conceptual map deliberately has multiple connections, not a hierarchy.

A capability rhizome rather than a prescribed task tree. Evidence determines which connection becomes productive.

An experiment may motivate a mathematical reformulation. A proof may reveal a better representation. A composed implementation may invalidate an apparently promising component. A failed implementation may yield a reusable mathematical insight.

Agents now have explicit permission to follow these connections within a consequential investigation.

## 5. Less administrative self-reproduction

The 49 historical PRs have been closed. The terminality policy and non-PR incident inscription mechanism are merged, with all 108 swarm tests passing.

Passive operational records no longer inherently require another integration PR.

There are still approximately 50 open PRs, some of which represent genuine unresolved obligations. The next swarm may therefore perform some recovery and integration work before undertaking discretionary research.

That is desirable where it removes an actual obstruction. What we want to eliminate is the repeated expenditure on settled matters.

## 6. The destination has changed

Wikidata ×4 · i9-10900K · approximately 839 MB

**10 GB/s**

| | Throughput | Whole-decoder budget |
|---|---:|---|
| Established reference | 4.8 GB/s | 174.9 ms |
| Original gzip milestone | 6.0 GB/s | 139.8 ms |
| New research destination | 10.0 GB/s | 83.9 ms |

Required reduction from the cited reference wall time

**52%**

> **Figure reconstruction note (added):** Card with workload caption and large 10 GB/s headline. Three horizontal bars, 23 px high, with lengths 48%, 60%, 100% of the neutral track. Established reference grey #94a3b8, original gzip milestone blue #6488b7, new research destination green #16a34a. Labels above each bar, values right-aligned, with the time followed by "whole-decoder budget" below each. A divider separates the final 52% statistic.

This is now the explicit research destination in the shared environment, not merely an aspiration in our conversation.

Smaller useful improvements can still ship. But the agents are encouraged to question the underlying factorisation of decoding rather than treating it as immutable.

---

## What has deliberately not changed

| Existing capacity | Status |
|---|---|
| Independent agent recruitment | Preserved |
| Decentralised work acquisition | Preserved |
| Configured swarm population | Unchanged |
| Atomic claims and ownership | Preserved |
| Multi-step execution pressure | Reinforced |
| Recovery and continuation machinery | Preserved |
| Automatic eligible integration | Preserved |
| Workstation validation | Preserved |
| Correctness and production gates | Preserved |
| Spending limits | Unchanged |
| Human conversational coordination | Not introduced |

## Are we ready?

**Yes. I would run the next swarm normally.** No special launch prompt, distributed mission briefing or human explanation of the changes should be necessary.

The relevant shared state is already available:

- [Compact agent entry instructions](https://github.com/lmmx/mibz2/blob/master/CLAUDE.md)
- [Capability research approach](https://github.com/lmmx/mibz2/blob/master/frontier/CAPABILITIES.md)
- [Detailed methodological study](https://github.com/lmmx/mibz2/tree/master/docs/journal/2026-12-02-buzzsaw-methodology)

There are still limitations. We haven't observed the new approach in operation, the reusable experimental capabilities still need developing, and not every historical source of administrative pressure has been eliminated mechanically. The first chatbot's PR #2134 also remains open with its proposed methodology-mining claim.

I would resist further discretionary reform until we have seen what the next population actually achieves.

The important test is whether the next swarm spends more of its existence performing mathematics, inventing algorithms, writing implementations and experimenting — and whether those activities produce deeper, more substantial results.

**We have changed the research regime without dismantling the engine. Now we need to expose it to the problem again.**
