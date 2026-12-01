# Part V (provisional) — The Splendour of the Short-Term Idea

> **DRAFT FOR OWNER REVIEW ONLY (UNPUBLISHED).** Instalment 5 of a five-part blog series (incorporated per the owner's 1 December 19:03 UTC clarification; provisional title and exact boundaries remain open for owner review; see the [internal draft index](README.md) and [editorial apparatus](editorial-apparatus.md)). Prepared outside `docs/site/` under the owner's 1 December 2026 drafting authorisation; publication, scheduling, cross-posting, and venue remain reserved for separate owner approval.

*How discontinuous, bounded contributions can participate in a long-horizon inquiry—and what letting go changes about human attention.*

---

## Waking up to a plateau

Parts I through IV traced a practical arc: replacing a central coordinator with a custodian and shared frontier, discovering which distributed-systems assumptions broke across harnesses and hosts, decomposing a hard algorithmic search into reusable exact ingredients, and teaching the environment to sense its own drift. Running beneath all four parts is a quieter question that first drew me to *A Thousand Plateaus*: if no single participant stays alive long enough to carry the whole investigation in its head, what holds the intellectual work together?

Near the end of the introduction to *A Thousand Plateaus* (pp. 21–22 in Brian Massumi's English translation; [source record](https://github.com/qu-reeds/asoc-autom/blob/master/sources/deleuze-guattari-1980.md), with direct wording to be collated against the printed edition before publication), Deleuze and Guattari describe how they composed the book itself. Rather than chapters arranged toward a single culmination, they worked on distinct *plateaus* in interrupted increments: waking each morning, asking which plateau to tackle that day, writing five lines here and ten there, and watching lines wander from one plateau to another "like columns of tiny ants." Instead of forcing every thought into a predetermined narrative arc, they let the immediate problem under consideration take primacy and allowed connections across plateaus to emerge as they wrote.

There is an unmistakable resonance with a fresh swarm participant arriving at the frontier and executing `take one`—reading the shared state, choosing whichever obligation matters most now, contributing a bounded increment, and departing cleanly. I want to take that correspondence seriously rather than treat it as a clever pun, which means being precise about where the analogy holds and where it stops.

First, a bounded task is **not** itself a Batesonian plateau. As our companion reading in `asoc-autom` notes ([*Finite tasks, enduring plateaus*](https://github.com/qu-reeds/asoc-autom/blob/master/lines/tasks-and-plateaus.md)), Gregory Bateson's concept of a plateau refers to a continuous, self-vibrating, non-escalating region of intensities—not simply a ticket that survives interruption. In a research repository, three different timescales sit stacked on top of one another: a **bounded contribution** (one participant's `take one`), an **answerable question** (a claim with a frozen stop test), and an **enduring region of inquiry** (a long-lived research programme such as the decoder's hybrid model or the permutation atlas). Conflating the first with the third would cheapen both.

Second, Deleuze and Guattari issue a sharp warning on that same page (p. 22) against what they call *techno-narcissism*: typographical cleverness, lexical agility, or scattered vocabulary never construct a multiplicity on their own. More often they merely disguise an intact unity behind a fragmented surface. To attain the multiple, you need a method that actually constructs it. The same holds for an agent swarm. Sprinkling philosophical terms over a repository—or splitting one prompt into forty chat tabs—constructs nothing unless the underlying mechanics (atomic leases, append-only evidence, frozen gates, and honest departure checks) actually make independent work composable.

---

## Short-term Ideas and acting across discontinuity

Earlier in the same introduction (p. 15 of Massumi's translation; [source record](https://github.com/qu-reeds/asoc-autom/blob/master/sources/deleuze-guattari-1980.md)), Deleuze and Guattari draw a contrast between two kinds of memory that sharpened how I think about disposable sessions. Long-term memory, in their framing, is arborescent and centralised—an imprint, engram, or tracing. Short-term memory is of the rhizome or diagram type. Crucially, they argue the difference is not merely duration: the two do not apprehend the same thing. Short-term memory is not subject to a law of contiguity or immediacy to its object; it includes forgetting as a process, and it can act at a distance or return long afterwards under conditions of discontinuity and rupture. They name this *"the splendour of the short-term Idea"* (with a capital *I*): one writes using short-term memory and short-term Ideas, even if one later reads or rereads using long-term memory of long-term concepts.

Let me keep the evidentiary boundary razor-sharp: **a language model's context window is not biological short-term memory**, and this is a conceptual reading of a philosophical text, not a claim about neuroscience or human cognition. What the distinction illuminates is an organisational puzzle. We are conditioned to assume that serious intellectual work requires continuous presence—one uninterrupted thread of attention holding every premise in mind from start to finish. Yet an isolated session working under a tight context boundary *must* forget almost everything that came before it, and *will* terminate the moment its bounded contribution lands.

How, then, does a short-lived contribution participate in a much longer inquiry? Because **the Idea need not remain contiguous with the session that produced it**. When a participant tests a narrow hypothesis, proves an exact structural identity, or documents a clean obstruction—and leaves that result in a durable, exact, self-contained form rather than trapped inside a chat transcript—its usefulness is decoupled from the session's lifetime. Forgetting the conversational scaffolding is not a defect; it is what prevents yesterday's stale priors from distorting tomorrow's reading, while the verified artefact remains available to return at a distance when a different inquiry suddenly needs it.

![Figure 6: Short-Term Contributions Acting Across Discontinuity via a Durable Medium](figures/fig6-short-term-idea-non-contiguity.svg)

*Figure 6 — Conceptual architecture of discontinuous continuity. Short-lived participants arrive with fresh contexts, perform bounded work, and retire; forgetting discards conversational scaffolding while durable exact artefacts (deltas, structural obstructions, atlas records) persist in shared regions of inquiry. A later participant working on a distinct problem can retrieve an earlier exact result across discontinuity without inheriting the original session. This illustrates a repository design for non-contiguous reuse, not an equivalence between model context windows and biological memory, nor a demonstrated instance of unexpected cross-fertilisation.*

---

## A medium for non-contiguous reuse

In [Part III](part-3-the-shape-of-the-work.md), we looked at what the [Permutation Atlas](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/README.md) does mechanically: separating product discovery, constructor golf, generic library incubation, and current decoder valuation. Seen through the lens of the short-term Idea, the atlas is more than a bookkeeping trick for avoiding discouraged engineers—it is a concrete medium engineered to let exact results survive discontinuity.

In an arborescent workflow, a constructor that runs slower than today's production decoder is discarded as a dead end, and its exact lemmas, benchmarks, and structural measurements vanish into closed branches. In the atlas, an exact product witness, a negative structural obstruction, or an unpriced constructor record remains first-class durable state. Its validity does not depend on today's whole-decoder budget. If a later shift in another station changes the decoder's available headroom, or a new primitive discovered for an unrelated representation cuts the cost of a shared subroutine, an earlier exact receipt is still sitting there—verified, scoped, and ready to be revalued without anyone having to reconstruct the session that built it.

Honesty requires keeping design and proof apart: **engineering a medium that permits unexpected cross-fertilisation is not the same as having already demonstrated one**. That an uneven wave of constructor-golf increments and product discoveries will eventually connect across inquiries to yield a breakthrough whole-decoder speedup remains a live research hypothesis, not a settled finding. What the medium *already* achieves is more modest and concrete: it prevents partial exact knowledge from being destroyed merely because its originating session ended before the whole-system payoff arrived.

---

## Without a General: states, not fixed seats

This brings the philosophical thread full circle to the computational work that first caught Deleuze and Guattari's eye in Rosenstiehl and Petitot's 1974 paper ([my English translation](https://github.com/qu-reeds/asoc-autom/blob/master/texts/automate-asocial/translation.md); [reading site](https://reed.spin.systems/automate-asocial)). Alongside the contrast between centred trees and acentric graphs, *A Thousand Plateaus* picks up two formal ideas directly from that automata-theory lineage ([`asoc-autom` source record](https://github.com/qu-reeds/asoc-autom/blob/master/sources/deleuze-guattari-1980.md)): coordinating a distributed network without a capital-G **General** (explicitly referencing the firing-squad synchronisation problem, in which a line of identical finite-state machines reaches global synchrony through local neighbour interactions alone), and characterising each element solely by its **current state** rather than a permanent identity or allotted seat.

Again, formal computational theorems and organisational metaphors are distinct things. A coding repository is not a synchronous cellular automaton executing the firing-squad algorithm, and I make no speculation about Deleuze and Guattari's personal relationship with computing hardware. What remains remarkably contemporary in that framework is the operational stance: treat participants as state-bearing instances passing through a shared medium, keep synchronisation local to real dependencies, and let durable state—not a central General—carry continuity across time.

---

## Trusting the system enough to let go

We return now to where [Part I](part-1-dropping-the-coordinator.md) began: *if you love something, let it go.*

Across these five parts—dropping the coordinator for a custodian, learning from the failures of preservation, portability, global barriers, and physical host limits, reorganising combinatorial search into an atlas, introducing local sensors for systemic drift, and structuring durable artefacts to outlive disposable sessions—the lesson is consistent. Letting go has nothing to do with indifference or blind faith. You can only relinquish valuable unfinished work when the environment surrounding it makes trustworthy continuation more likely than silent drift.

Nor does the human disappear. Designing for absence is not an abdication of ownership; it is a change in the *kind* of attention you spend. I still set the constitutional frame: the research north star, the spending ceilings, the frozen experimental invariants, and the narrow boundary of owner-reserved decisions. What changes is what fills the hours between those decisions. Instead of sitting at the hub of a star—translating findings into bespoke prompts, answering hesitations in real time, and spending finite attention on process theatre—you step back to problem formation: noticing which assumptions failed, shaping new representations such as the Permutation Atlas, introducing a new sensor when the collective loses cadence, and reading verified results with fresh eyes. And because participants operate inside durable rules rather than private chat threads, they are beginning to participate in problem formation too—proposing claims, falsifying dead ends, golfing constructors, and repairing the protocols that govern them.

To keep the record honest, the open empirical limits stay plainly on the table alongside those possibilities:

- **Efficiency and cache economics remain unmeasured:** I have not run a matched-token comparison proving this acentric swarm outperforms a restarted solo agent or coordinated team ([Paradigm 3](https://www.paradigm3.org/research/swarms)'s stepping-on-toes overhead remains an open question), nor quantified the prompt-cache hits sacrificed by fresh disposable sessions.
- **Cross-harness parity and host scaling are unfinished:** Codex's blocked outbound GitHub API host and missing native archive, manual discipline after reconnect inventory loss, and the 40-peer shared-devbox CPU ceiling (with smaller separate devbox batches still prospective) remain real boundaries.
- **Several mechanisms remain prospective:** CI-scope sensing has not yet been implemented, unexpected cross-fertilisation across the Permutation Atlas remains a hypothesis rather than a demonstrated production breakthrough, and multi-user collaboration across distinct harnesses and subscriptions is a future possibility rather than an established workflow.

Even with those boundaries plainly acknowledged, the centre of gravity has shifted. Once you see a repository hold its own invariants, route around broken assumptions, sense its own stalls, and preserve exact partial discoveries across the coming and going of disposable sessions, going back to ship yapping feels like returning to manual relaying. I am putting these mechanisms, failures, and open questions into the open in the hope that other practitioners will test them, break them, and improve on them—so that more of our scarce human attention goes back to thinking, and less to talking machines through the mechanics of their own work.

---

*Internal draft navigation: [← Part IV (provisional) — The Stigmergic Turn](part-4-the-stigmergic-turn.md) · [Draft Index](README.md) · [Internal Editorial Apparatus](editorial-apparatus.md)*
