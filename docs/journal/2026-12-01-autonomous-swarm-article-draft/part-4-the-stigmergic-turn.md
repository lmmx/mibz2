# Part IV (provisional) — The Stigmergic Turn

> **DRAFT FOR OWNER REVIEW ONLY (UNPUBLISHED).** Provisional instalment 4 of a planned blog series (instalment number, final series length, and placement of the closing movement remain provisional while the owner revisits the outline; see the [internal draft index](README.md) and [editorial apparatus](editorial-apparatus.md)). Prepared outside `docs/site/` under the owner's 1 December 2026 drafting authorisation; publication, scheduling, cross-posting, and venue remain reserved for separate owner approval.

*Instead of managing a swarm through reactive fixes or ever-longer prose instructions, teach the shared environment to sense drift and expose the smallest legitimate remedy.*

---

## Three orders of intervention

Recall the opening complaint in [Part I](part-1-dropping-the-coordinator.md) about ship yapping. The deeper frustration was never about talking; it was about operating at the lowest possible level of abstraction—issuing reactive, one-off commands. Software teams have known for decades why reactive work fails to scale: you do not answer a million user questions one by one when searchable documentation can handle the load indirectly.

Working with autonomous coding agents has pushed me to distinguish **three orders of intervention** when something goes wrong:

- **First order — direct command:** you spot a defect and tell an agent to fix that instance. A drafted blog post reads clumsily, so you ask for a rewrite of paragraph three.
- **Second order — the agentic turn:** you fix the instance *and* update the standing instruction that produced it—a skill file, a protocol document, a `CLAUDE.md` or `AGENTS.md`. In my own sessions, "fix this durably" means modifying the procedure so future sessions do not repeat the mistake. This is an authentic leap, yet merely accumulating capitalised Markdown files does not solve the problem; it shifts the weight onto the quality of the protocol, and it remains fundamentally reactive. You still have to notice each new failure mode yourself, and no static runbook can foresee where a multi-stage workflow will stall halfway through.
- **Third order — the stigmergic turn:** instead of adding another standing rule demanding vigilance, you encode a **material condition the environment can sense** and pair it with an attractive, legitimate corrective response.

A concrete everyday frustration makes the boundary between the second and third orders unmistakable: **waiting on irrelevant continuous-integration checks**. Our repository already has a standing second-order rule in [`CLAUDE.md`](https://github.com/lmmx/mibz2/blob/master/CLAUDE.md#the-merge-gates-every-agent-that-merges) explaining when *not* to wait for unreachable CI jobs, paired with a workflow-level diff classifier ([`.github/ci_scope.py`](https://github.com/lmmx/mibz2/blob/master/.github/ci_scope.py)) that skips heavy decoder and packaging suites for completely classified prose and frontier-data diffs. Even with that standing instruction written down in plain English, I still routinely watch agents sit around waiting for unrelated software builds on Markdown-only documentation changes—polling every check on a pull request indiscriminately rather than checking which gates actually apply to the files they touched.

That is a textbook limit of second-order prose instructions, and a natural **prospective** candidate for third-order sensing: deriving the exact relevant gating checks directly from the change scope and required merge rules, and surfacing only that narrowed set of applicable checks—so participants neither stall on unrelated builds nor bypass genuinely required verification. To keep the evidentiary boundary clear, **I have not yet built or deployed this CI-scope sensing mechanism**; it is a prospective example of the third order, not an implemented feature, and it must never skip a check that genuinely applies to the diff.

The closest intuitive image for this third order is an **immune response**. Operational incident logs already let failures outlive disposable sessions so later participants can repair them. Sensed regulatory pressures go one step further: they detect when the collective itself is drifting out of form, even when every individual session appears to be behaving sensibly.

---

## Thom's mosquito cloud and maintaining form without a king

How does an acentric collective keep its shape without a commander at the centre?

In my English translation of Rosenstiehl and Petitot's 1974 paper ([p. 50](https://github.com/qu-reeds/asoc-autom/blob/master/texts/automate-asocial/translation.md#p50), [note 10](https://github.com/qu-reeds/asoc-autom/blob/master/texts/automate-asocial/translation.md#fn-10); also readable at [reed.spin.systems/automate-asocial](https://reed.spin.systems/automate-asocial)), they quote the mathematician René Thom (*Stabilité structurelle et morphogenèse*, p. 319; [source record](https://github.com/qu-reeds/asoc-autom/blob/master/sources/thom-stabilite-structurelle.md)) on "fluid" societies, whose simplest image is a cloud of mosquitoes:

> *"Each individual in the group moves randomly until it sees all its fellows in the same half-space; it then hastens to alter its movement so as to re-enter the group. Here, stability is ensured 'catastrophically' by a barrier that ensures a discontinuity in behaviour."*

No mosquito takes orders from a king at the centre of the swarm, nor holds a global blueprint of the cloud. Each individual senses a purely local condition: while companions surround it on all sides, it wanders freely; the instant it crosses the boundary and finds every neighbour concentrated in a single half-space, the sudden discontinuity turns it back inward. Anyone familiar with Craig Reynolds's [Boids](https://en.wikipedia.org/wiki/Boids) simulation—or with the textbook picture of gas molecules bouncing off the inside of a balloon wall to create pressure—recognises the mechanism immediately.

Both are explanatory analogies, and Rosenstiehl and Petitot themselves warn on the closing page of their article ([p. 62](https://github.com/qu-reeds/asoc-autom/blob/master/texts/automate-asocial/translation.md#p62)) against abusing the metaphor of acentrism, pointing out that any finite acentric network of automata could in principle be simulated by one monstrous centralising automaton. In our repository, losing form rarely means complete stillness; it means **dissolution of cadence**. Remember the overnight release `v0.5.18` stall from [Part II](part-2-things-fall-apart.md). Participants were busy taking research claims, yet the release cycle had stretched and stopped advancing. Telling every agent "remember to care about releases" was too vague, and manually tossing tasks into a human-curated fast-pass queue would have dragged me straight back into reactive management. What the swarm needed was a boundary signal—a feedback loop, like upregulation in systems biology—that rises automatically when a release stops moving and vanishes the moment the unmet dependency clears.

---

## Sensate backpressure in practice

In the repository, this mechanism acquired a slightly grand-sounding name: [**sensate backpressure**](https://github.com/lmmx/mibz2/blob/master/frontier/sensate-backpressure.md). The phrase is less important than what it actually does—and what it explicitly does *not* claim. "Sensation" here does not mean sentience; it means a deterministic, bounded projection computed by our Python frontier tool from real Git and GitHub state. "Backpressure" is an analogy to flow control and negative feedback, not a claim of mathematical equivalence to network backpressure theorems or proved control stability.

Crucially, the architecture keeps **three questions strictly separate**:

- **Pressure** asks *which work is most valuable right now?* (derived, reversible effective priority shown in the brief).
- **Readiness** asks *when does a specific dependency permit progress?* (local continuation state, without any global watcher).
- **Ownership** asks *who holds exclusive authority to act?* (atomic Git leases, capability checks, and frozen gates).

Pressure is never permission. A sensed urgency never overrides an active lease, skips an independent safety review, waives a frozen test, or authorises new spending.

![Figure 5: Three Orders of Intervention, Thom's Mosquito Cloud, and Sensate Backpressure](figures/fig5-stigmergic-turn-mosquito-cloud.svg)

*Figure 5 — From reactive commands to sensed form. Top: the progression across three orders of intervention (noting prospective CI-scope sensing as not yet implemented). Bottom left: Thom's boundary-discontinuity analogy beside the three concrete sensors implemented in the repository's deterministic frontier brief (bottom right). Each sensor derives reversible priority from shared state and clears automatically on verified relief, without assigning tasks or bypassing ownership and verification gates. The physical analogy is explanatory only: no literal sentience or proved control-system stability is claimed.*

Three concrete sensors already operate in mibz2—each born from a real failure of cadence:

1. **Workstation replenishment pressure** ([claim](https://github.com/lmmx/mibz2/blob/master/frontier/claims/workstation-pressure.toml)). Earlier, my desktop benchmark queue went dry for days while cloud agents worked on unrelated probes, forcing manual intervention to elevate three prerequisites. The sensor now inspects the repository's queue, ready tags, and archived evidence bundles. Whenever all queued entries already have archived evidence, the brief automatically derives top priority for the shortest eligible upstream path—reviewing a ready prototype, fixing a blocker, or preparing a frozen recipe—to supply useful validation work. Once replenished, the pressure disappears. It fails closed on missing data, never confuses an empty repository queue with proof that the physical machine is idle across other projects, and forbids inventing busywork merely to keep hardware warm.
2. **Result-to-release and release-completion pressure** ([claim](https://github.com/lmmx/mibz2/blob/master/frontier/claims/ship-completion-pressure.toml)). Born directly from the overnight release `v0.5.18` stall, the sensor refuses to treat a blocked release card as "nothing due." As long as accepted default-path software sits untagged—or a published release still lacks its required post-release scaling and crossover reports—the brief traces the actual unmet gate (review, recalibration, preflight queue pin, evidence readback, publication, or reporting) and holds top-priority attraction on that exact dependency until it resolves, while deferring unrelated merges that would invalidate a candidate under validation.
3. **Editorial coverage pressure** ([design specification](https://github.com/lmmx/mibz2/blob/master/frontier/EDITORIAL.md) and [`editorial_pressure.py`](https://github.com/lmmx/mibz2/blob/master/frontier/tools/editorial_pressure.py)). I wanted genuine discoveries to reach outside readers, yet watching autonomous agents write blog posts uncovered a familiar hazard: agents happily drafted posts about trivial tweaks or unverified ideas. The editorial sensor solves this without installing an editor-in-chief or a writing quota. At every fresh checkpoint, it joins active research against structured positive findings and tracks every new or revised session delta against the *actual published blog corpus*. What it attracts is not an automatic post, but a bounded, atomically leased **coverage assessment**—requiring a participant to read the primary evidence and existing articles and record a semantic verdict: *already covered*, *genuine gap*, *update needed*, or *not news*. Marking an unexciting change as *"not news"* is an honourable outcome that clears the signal cleanly; only an evidenced gap attracts writing work under the blog's strict reader gates.

What pleased me most about building these sensors was how cleanly high-level natural-language descriptions of systemic drift translated into deterministic projections—and how completely they broke the habit of trying to manage a collective through endless prose instructions.

---

## Trusting the system enough to let go *(provisional series closing)*

We return to where [Part I](part-1-dropping-the-coordinator.md) began: *if you love something, let it go.*

Having walked through the retirement of the coordinator, the messy breakdown of custody, portability, and shared-host compute, the reorganisation of combinatorial research into an atlas, and the shift toward sensed regulation, it should be clear that letting go has nothing to do with indifference or blind faith. You can only relinquish valuable unfinished work when the environment surrounding it makes trustworthy continuation more likely than drift.

Nor does the human disappear. Designing for absence is not an abdication of ownership; it is a change in the *kind* of authority you exercise. I still define the constitutional frame: the research north star, the spending ceilings, the frozen invariants, and the small boundary of owner-reserved decisions. What I no longer do is sit in the middle of the graph, translating every finding into the next prompt and answering every hesitation in real time. The agents are no longer autonomous merely in how they *execute* an assigned ticket; they are beginning to participate in *problem formation* itself—proposing claims, falsifying dead ends, golfing constructors, and repairing the very protocols that govern them.

Intellectual honesty requires ending with a clear ledger of what this experiment has **not** yet demonstrated:

- **No controlled head-to-head proof of efficiency.** I have not run a matched-token experiment proving that this acentric swarm beats a restarted solo agent or a coordinated team on throughput or total token cost. [Paradigm 3](https://www.paradigm3.org/research/swarms)'s warning about stepping-on-toes overhead remains a live empirical question.
- **An unmeasured prompt-cache trade-off.** Disposable fresh sessions avoid stale context and single-point stalls, yet sacrifice long-session cache hits; I believe the research and velocity gains outweigh the cache loss, but that remains a judgement rather than a measured comparison.
- **Unfinished cross-harness parity and host scaling.** Operational equivalence across Claude Code, Antigravity, and Codex works in principle and in specific verified runs, yet real platform and physical-host limits remain—including Codex's blocked outbound GitHub API host and missing native archive, the manual discipline required when custody inventories vanish across reconnects, and the shared-devbox CPU oversubscription exposed at 40 peers (with smaller separate devbox batches still a prospective response rather than a demonstrated fix).
- **Prospective sensors and research payoffs.** CI-scope sensing to keep participants from waiting on unrelated builds has not yet been built; similarly, the hope that uneven constructor-golf increments across the Permutation Atlas will cross-fertilise into an unexpected whole-decoder breakthrough, and the vision of collaborators sharing stigmergic repositories across different harnesses and subscriptions, remain live hypotheses rather than settled outcomes.

Even with those caveats squarely on the table, something real has shifted. Once you experience leaving a hard technical problem inside an environment that can guard its own invariants, route around obstacles, sense its own stalls, and greet you the next morning with verified evidence rather than a backlog of chat questions, it is hard to imagine going back to ship yapping. I am putting these mechanisms and failures out in the open in the hope that other practitioners will test them, critique them, break them, and share what works—so that more of our scarce attention goes back to thinking, and less to talking machines through the mechanics of their own work.

---

*Internal draft navigation: [← Part III (provisional) — The Shape of the Work](part-3-the-shape-of-the-work.md) · [Draft Index](README.md) · [Internal Editorial Apparatus](editorial-apparatus.md)*
