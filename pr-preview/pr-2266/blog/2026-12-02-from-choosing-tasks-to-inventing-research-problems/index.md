[mibz2 · Research blog](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/index.md>)

# From choosing tasks to inventing research problems

Opening broad research lines to parallel work lets fresh agents frame their own bounded questions, moving our method from picking tasks to forming new problems.

2 December 2026 · 11 min read · [Meta](<#5-what-stands-today-what-comes-next-and-how-it-can-fail>)

In our five-part [*Letting go*](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-12-01-letting-go-1-from-coordinator-to-custodian/index.md>) series, we showed how [mibz2](<https://github.com/lmmx/mibz2>) replaced a central coordinator with fresh sessions sharing a Git repository. Each session reads the current state, claims one bounded task atomically, checks its work against frozen rules, and leaves. That broke the bottleneck at the centre of the team. Yet it left a quieter bottleneck intact inside the research itself.

Making participants independent did not make their research territories independent. Four broad research lines still lived as single recurring claims. Each claim locked an entire directory tree and a single name covering the whole field. Only one session could enter a line at once, and any open pull request froze that line until it merged. When a wave of agents arrived, one took the research lock and the rest drifted into reviews, audits, and housekeeping. We had taken apart the tree of command while leaving the tree of work standing.

This article sets out a committed shift in how we organise autonomous research. Its core rule is plain: **own conflicting writes, never own an intellectual question.** On that footing, we are reshaping the shared environment so material gaps in our evidence elicit new questions rather than wait for pre-written tasks. Two boundaries stay clear from the outset. The acquisition change that turns broad programmes into non-exclusive entry points is already implemented, verified in sandbox tests, and merged. The next step—extending our repository sensors so fresh sessions perceive fertile gaps across domains without a human prompt—is a committed direction, not yet running code, and its hoped-for swarm effects remain to be observed.

The argument moves through five sections. [Section 1](<#1-dismantling-the-tree-of-work-not-just-the-tree-of-command>) shows how exclusive domain locks reproduced hierarchy and explains the merged mechanism that breaks them. [Section 2](<#2-how-a-new-problem-actually-forms-transport-compressibility>) traces a concrete mathematical encounter—selective partial contraction, labelled intervals, and an independent test of *transport compressibility* that yielded both an obstruction and a sharp pivot. [Section 3](<#3-seeing-the-grass-in-things-generative-sensing>) sets out the proposed generative counterpart to our existing self-relieving sensors. [Section 4](<#4-proliferating-ideas-without-escalating-bureaucracy>) explains how short-term Ideas can multiply inside a finite budget without breeding administrative sprawl. [Section 5](<#5-what-stands-today-what-comes-next-and-how-it-can-fail>) draws the exact line between what is built, what is observed, what is committed next, and what would falsify the design.

---

## 1\. Dismantling the tree of work, not just the tree of command

In [Part I of *Letting go*](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-12-01-letting-go-1-from-coordinator-to-custodian/index.md>), we borrowed Gilles Deleuze and Félix Guattari's figure of the *radicle*. A radicle looks like a plural tangle of roots on the surface while concealing an unbroken unity beneath (*A Thousand Plateaus*, p. 5). On page 22 of the same introduction, they state the practical test: *"To attain the multiple, one must have a method that effectively constructs it."* Changing the vocabulary or launching more sessions is what they call techno-narcissism if a hidden unity still channels how work moves.

Our own recurring claims failed that test in a concrete way. In the [Permutation Atlas](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-12-01-letting-go-3-the-shape-of-the-work/index.md>), product discovery reserved the whole product-probes folder, the whole receipts folder, and one domain-wide mechanism name. Constructor golf and decoder composition worked the same way. If one session wanted to study algebraic conjugacy while another wanted to test selective shortcut pruning on dense text, their code shared zero mutable files. The atomic lock blocked the second session anyway because both fell under one programme name. Worse, once the few active research locks were held, spare sessions turned to routine editorial checks and meta-consolidation until housekeeping began crowding out decoder mathematics. (A separate operational fix paused blanket routine editorial mining and scoped receipts to relevant evidence, easing the symptom without fixing the lock.)

The conceptual mix-up behind that lock is easy to untangle. Earlier work separated three timescales: a finite session **contribution**, an answerable **question** with a falsifier, and an enduring **research programme**. A **capability** sits beside all three without matching any of them. It is an operation the collective makes usable for future inquiries: an exact mathematical contract with a checker, a faster constructor, a representation paired with a real consumer, or a composed decoder slice with full paid costs. A capability is what an investigation leaves behind. It is not a recurring ticket that only one worker may hold.

On 2 December 2026, we merged the mechanical change that enforces this split. Four broad lines—product discovery, constructor golf, atlas valuation, and a new decoder-composition line—are now **non-exclusive programmes**. A programme owns no paths and no mechanism names, and the frontier tool refuses any bare claim on the programme itself. Instead, an arriving session states its own bounded investigation inside one programme or across several, and acquires an atomic lease over three narrow scopes:

- an isolated probe directory named for that investigation alone;
- a narrow mechanism label naming the specific algorithmic move under test (rejecting names that echo a whole programme or claim);
- any shared canonical surface the work genuinely edits, such as the central atlas catalogue or one new receipt file, declared explicitly so exclusive locks still protect shared files.

Every existing safety guard stays intact. Atomic compare-and-swap still advances the shared admission epoch and respects the live-hold ceiling. It still refuses work under quiet or drain states, honours open flags, and blocks reopening any investigation or mechanism that already has a terminal dead-end verdict. Production decoder files and the workstation benchmark queue stay outside investigation leases and still require ordinary exclusive claims.

Six hermetic sandbox tests now check these rules directly. Four independent clones acquire four distinct investigations inside one programme at the same time. Collisions on a slug, a narrow mechanism, or an implementation path are refused. Bare programme claims, whole-directory grabs, production-path grabs, and domain-wide mechanism names all fail closed. Shared canonical surfaces stay exclusive, and damaged leases keep every scope they still declare. An independent review before merge caught three real defects—damaged leases dropping scope, bad metadata crashing the brief, and unchecked root paths—and closed each with a regression test.

Three movements in organising autonomous research

From locked domains to open problem formation. Panel 1 shows the bottleneck we hit after dropping the coordinator: exclusive programme claims serialised independent work and pushed spare sessions into administration. Panel 2 shows the non-exclusive programme mechanism now merged and verified in sandbox tests. Panel 3 shows the committed third movement—exposing material tensions across permeable domains—which is not yet implemented and not yet observed in autonomous swarms.

Breaking the domain lock fixes concurrency. Yet a subtler unity remains inside the merged mechanism. Every participant still enters through a named programme, inherits its research roots and stopping contract, and reads a brief sorted by those labels. We have built multiplicity in acquisition. We have not yet built multiplicity in how problems form.

---

## 2\. How a new problem actually forms: transport compressibility

To see why that second step matters, leave process design aside and watch a real mathematical problem form inside mibz2.

Undoing bzip2's block compression means inverting the Burrows–Wheeler transform (BWT). Each block of up to 900 thousand bytes defines a permutation sending every sorted row to the row holding the next output byte. As [earlier posts](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-11-08-inverse-bwt-navigation/index.md>) explained, every run of equal bytes in the last column shifts together as one contiguous **band**. A repetitive 900 KiB Wikidata block breaks into about 66 thousand bands; denser Rust source, JSON, and Markdown blocks break into 250 to 375 thousand. Walking that permutation row by row misses CPU caches constantly. Much of our mathematical work therefore asks whether we can contract common multi-byte words into shortcuts, and whether we can build those shortcuts online fast enough to beat our shipped decoders.

Over two days in early December, four separate threads met in the repository without anyone scheduling their collision:

1. **Exact labelled-interval composition.** A formal probe proved that composing two band maps with \\(B\_p\\) and \\(B\_q\\) bands yields at most \\(B\_p + B\_q - 1\\) raw pieces in band space, with no row walk. It also proved a tight obstruction. On a cyclic shift where one row has a distinct label, taking the \\(k\\)-th power forces at least \\(\\min(n, k + 1)\\) bands (33 bands against 2 unlabelled at \\(n = 64, k = 32\\)). Labels alone split intervals even when the underlying permutation stays tiny.
2. **Sparse boundary geometry.** Our [near-Monge slab partitioning result](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-12-02-cutting-the-bwt-into-cache-sized-slabs/index.md>) proved that for every block, the band-overlap graph has at most \\(2B - 1\\) edges. Beneath an apparently tangled permutation lies a sparse boundary geometry.
3. **Selective partial contraction.** A product study on a two-vCPU Haswell cloud machine turned up both a sharp negative result and a striking prebuilt consumer. On 116 held-out Wikidata blocks, dropping single-use shortcuts cut trie-build steps by 80.5% (15.37 million down to 3.00 million) and removed all one-use dictionary waste. Yet skipping those singleton rows forced 17.72 million single-byte fallback steps. That fallback slowed the consumer to 458–463 ms, more than twice mibz2's 207–213 ms run-skipping control. On denser corpora, however, a unified branchless four-lane table cut Rust-source consumer CPU time from 68.0 ms to 28.0 ms, or 2.4 times faster on baseline warm runs. The same layout sped up JSON and Markdown by 1.7 to 2.0 times while adding only 1–2% to table size. Two mechanisms drove that gain. Removing the shortcut-versus-fallback branch saved 12.1% to 29.7% across every test cell, and choosing words in BWT interval order beat disjoint orbit-greedy selection in all sixteen cells because overlapping rows held independent maximal shortcuts. The catch sat squarely in construction: building that Rust-source table offline took 1,470 ms, over thirty-five times the 40 ms consumer saving.
4. **Compressed substring indexing.** Reading the offline builder showed why it dragged. Even though it chose words in BWT interval order, it still found each destination by chasing individual rows through the permutation. Yet the BWT is the core of the FM-index (Ferragina and Manzini, 2000), which finds whole intervals of matching rows by backward rank queries without visiting individual rows.

Putting those four findings beside one another revealed a clean geometric link. Write \\(p\\) for the forward navigation map, and define the backward boundary transform for byte \\(c\\) as

\\\[ T\_c(t) = C\[c\] + \\operatorname{rank}\_c(L, t) \\\]

Here \\(C\[c\]\\) counts bytes smaller than \\(c\\), and \\(\\operatorname{rank}\_c(L, t)\\) counts occurrences of \\(c\\) before position \\(t\\) in the last column \\(L\\). Composing these maps along a word \\(w = c\_1 c\_2 \\cdots c\_k\\) gives \\(T\_w = T\_{c\_1} \\circ T\_{c\_2} \\circ \\cdots \\circ T\_{c\_k}\\). For any destination interval \\(\[a, b)\\), the count \\(T\_w(b) - T\_w(a)\\) tells us exactly how many rows in \\(\[a, b)\\) are reached right after emitting \\(w\\). Whenever

\\\[ T\_w(b) - T\_w(a) = b - a \\\]

the entire source interval translates rigidly onto \\(\[a, b)\\) with one shared emitted word. No individual row needs to be chased to verify where it lands.

Watch what that link did to our research categories. Previously, product discovery asked *which shortcut tables run fastest*, while constructor golf asked *how to build a fixed shortcut table more cheaply*. Once a word's transport geometry governs how cheaply we can infer its destinations from the input, those two stages dissolve into one harder question: **which exact objects are cheap to infer and cheap to consume together?** We provisionally called this property *transport compressibility*. We refused to turn it into a permanent programme; we treated it as a moving line connecting repetition of content with repetition of computation.

The transport-compressibility encounter: prebuilt disparity, transversal synthesis, and verified VM outcomes

How a new problem forms and mutates under evidence. Left: the measured prebuilt disparity on dense Rust source that made an alternative construction route attractive without dictating one. Right: four heterogeneous findings converged into an independent transport-geometry investigation that verified the boundary identity, refuted naive FM splitting on dense blocks, confirmed a run-space crossover on Wikidata, and pivoted via an adjoint backward-gather identity to a 15–29× faster online builder that still trails mibz2's shipped prefetching decoders.

What happened next shows why a concept works better as a moving line than as a fixed department. An independent investigation tested the transport-compressibility hypothesis in a standalone safe-Rust prototype on the same Haswell cloud machine. Its verified results reshaped the original conjecture along three distinct branches:

| Verified test branch (Haswell VM prototype) | Measured result | Scope and limit |
| --- | --- | --- |
| Finite identity &amp; dense FM splitting | Zero failures across 1,022,928 binary checks, 363 ternary, 300 multicycle, and 150 real blocks | Dense FM binary splitting needed 165–325M rank queries vs. 55–75M ordinary hops (obstruction) |
| Run-space Weiner build on Wikidata | Beat row-space layered build 1.47–1.50× (1,457–1,494 ms vs. 2,180–2,201 ms), inverting dense order | Band-native variant cut memory 3.22× (421 → 131 MB) but directory search slowed execution 3.3× |
| Adjoint backward gather + 8 KiB hot table | Cut online build 14.6–29.4× vs. offline builder; beat 4-lane (0.58–0.64×) and 8-lane (0.82–0.90×) controls on Wikidata | Strict pre-registered conjunctive gates failed; still 1.91–2.77× slower than shipped prefetching decoders (L1 data TLB bound) |

Look closely at that third branch. The author flipped forward scatter into an adjoint backward gather and paired it with an 8 KiB closed-form hot-symbol table built in roughly a microsecond. Online construction dropped to 36–48 ms on Rust source and JSON, 52–64 ms on Markdown, and 283–345 ms on Wikidata. That beat matched four-lane and eight-lane navigation controls online on Wikidata. Yet it stayed roughly two to three times slower than mibz2's shipped prefetching decoders because gathering across 256 active streams over 3.6 MB overwhelmed Haswell's 64-entry L1 data TLB.

That arc proves the methodological point far better than a clean win would. The conjecture did not need to survive in its first FM-splitting form to be fertile. Entering the gap between four unrelated results produced an exact obstruction, a confirmed regime crossover, and a backward-gather primitive that neither product discovery nor constructor golf had asked for. Still, a human reading across the repository had to spot that initial gap and write the prompt. Our next challenge is whether the repository itself can make such gaps perceptible to autonomous participants.

---

## 3\. Seeing the grass in things: generative sensing

In [Part IV of *Letting go*](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-12-01-letting-go-4-the-stigmergic-turn/index.md>), we introduced **sensate backpressure**: deterministic readings of repository state that raise priority on drift and clear once the remedy completes. Our three working sensors—workstation queue replenishment, release completion, and editorial coverage—are **restorative**. Each spots a known job that has stalled, points to its smallest remedy, and falls silent when that dependency clears.

Restorative sensing keeps a collective upright, yet it cannot induce new research questions. An untagged release has a known endpoint. A gap between a 28 ms consumer and a 1,470 ms builder is an unfinished possibility. Turning that possibility into a required ticket rebuilds the old task queue. Leaving it buried in hundreds of session notes hides it from every fresh session arriving with an empty context.

Deleuze and Guattari frame this sharply (*A Thousand Plateaus*, p. 23): *"The question is directly one of perceptual semiotics. It's not easy to see things in the middle, rather than looking down on them from above or up at them from below... It's not easy to see the grass in things and in words."* Strip away any philosophical mystique, and that is an engineering problem about the **perceptual surface of the frontier**—what a fresh session sees in its first thirty seconds.

Right now, the brief opens with obligations: open flags, stalled merges, queue starvation, pending reviews, consolidation, and programme occupancy. Its implicit question is *what needs finishing?* Our committed next step is to add a compact, advisory **generative counterpart** whose implicit question is *where do existing results form a productive tension?*

|  | Restorative sensing (operational) | Generative sensing (committed direction) |
| --- | --- | --- |
| Arises from | An unmet dependency or stalled cadence | A material disparity or reusable conjunction |
| Concrete example | Empty benchmark queue; untagged release | Fast prebuilt consumer beside expensive build |
| Expected response | The smallest determinate remedy | An independently formulated bounded inquiry |
| Relief condition | Dependency verified complete | Disparity dissolved, saturated, or refuted |
| Force | Often top-priority obligation | Advisory only; never mandatory |

What should that surface expose? Never a preferred hypothesis ("implement transport compressibility"), and never a single "fertility score" that invites gaming and sneaks back a hidden central scale. Instead, it should expose **grounded material differentials** read straight from existing receipts:

- a measured execution win blocked by construction cost (\\(E\_1 \< E\_0\\) while \\(C\_1 - C\_0 \> E\_0 - E\_1\\));
- a compact final representation whose builder still does disproportionate intermediate work;
- a newly proved exact operation sitting beside an older scoped obstruction whose limiting assumption it may bypass;
- live investigation occupancy and terminal refutations, so fresh sessions see what is covered and look elsewhere.

Three distinctions from pages 24–25 sharpen what this surface must refuse to become. First, *"Don't sow, grow offshoots!"* (p. 24). Rather than slicing sixteen tasks ahead of time to keep sixteen agents busy, let actual findings reshape the ground so new lines grow from real evidence. Second, *"The tree is filiation, but the rhizome is alliance, uniquely alliance"* (p. 25). Provenance must record where every fact came from, yet chronological ancestry must not dictate where inquiry goes next. A proof from Monday can turn fertile on Thursday when a new consumer shifts the economics; demanding a parent task for every probe turns the frontier back into a genealogy. Third, *"The middle is by no means an average; on the contrary, it is where things pick up speed"* (p. 25). Blending directions into one neat summary dulls the exact tensions that drive invention. Real acceleration cuts perpendicular to fixed categories—which is why we refuse to open a permanent "transversal research" programme. Instead, our committed direction keeps programme labels permeable for reading and preserves a category-free bounded route for questions that fit none of them.

The implementation boundary stays blunt: **none of this generative brief projection or category-free exploratory acquisition is built yet.** Inspecting the live repository before publication confirms that the merged code stops at non-exclusive programme entry. Exposing material tensions cleanly from structured receipts without adding upkeep is the engineering work ahead.

---

## 4\. Proliferating Ideas without escalating bureaucracy

An obvious worry follows at once. If autonomous sessions invent their own questions and cross domain walls freely, won't the swarm explode into half-finished claims, pull-request churn, and runaway compute?

The safeguard goes back to Gregory Bateson's cybernetic **plateau**, which we traced to his 1949 Bali essay in [Part V of *Letting go*](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-12-01-letting-go-5-the-splendour-of-the-short-term-idea/index.md>) (*Steps to an Ecology of Mind*, 1972, p. 121; cited in *A Thousand Plateaus*, p. 22). Bateson set *schismogenesis*—runaway self-amplifying escalation—against a *"continuing plateau of intensity"* held steady by self-corrective feedback. We watched schismogenesis up close when routine editorial checks started generating fresh notes that triggered further editorial checks. Decentralisation alone never prevents escalation.

Our answer separates **intellectual amplification** from **material escalation**. One bounded investigation, inside one atomic lease and one fixed budget, can test three conjectures cheaply, falsify two, develop one seriously, and leave one reusable counterexample beside an open conjecture. It ships one coherent contribution. Ideas multiply freely while session counts, live-hold ceilings, claim backlogs, and pull requests stay bounded. Recording a conjecture in an investigation log creates no duty to open a claim or launch another session; it simply changes the ground for whoever arrives later.

This echoes the tenth plateau of *A Thousand Plateaus*, where Deleuze and Guattari contrast rigid *molar* aggregates with *molecular* movement: *"Yes, all becomings are molecular"* (p. 275) and *"We oppose epidemic to filiation, contagion to heredity"* (p. 241). Forty independent sessions still act like a molar machine if each session merely inherits a fixed ticket from its department. A modest swarm turns molecular when the active unit is the operative Idea itself—an exact identity, an oracle, a tight counterexample, *"a little detail that starts to swell and carries you off"* (p. 292)—moving across disposable sessions by encounter rather than heredity.

One committed design principle follows, likewise not yet built: **safe early circulation of provisional findings.** Today our repository communicates mostly on completion, after an investigation finishes, cleans up, and merges. Yet an independently checkable intermediate artefact—a verified identity or small exhaustive falsifier—can sit in a durable checkpoint while its author keeps testing constructors. Marked explicitly as provisional, and never mistaken for confirmed or production evidence, it can act on another inquiry without needing its own pull request or review cycle.

Equally essential is Deleuze and Guattari's caveat later in that chapter (p. 303): molecular movement does not abolish stable molar supports, because it needs them for passage and landmarks. Contagion has a dark side too: a plausible mistake can spread across sessions as fast as a sound insight. That is why every material invariant stays firmly locked down:

| What remains stable (molar supports) | What stays mobile (molecular inquiry) |
| --- | --- |
| Exact byte and malformed-input contracts | Problem formulations and mathematical primitives |
| Atomic write ownership and live-hold ceilings | Boundaries between research domains |
| Frozen pre-data decision rules and verdicts | Short-term Ideas generated within one inquiry |
| Append-only evidence and exact commit pins | Non-chronological reuse of older theorems |
| Finite budgets, custody, and production gates | Variable research density across opportunities |

The left column makes the right column safe to trust; it does not tell the right column what to think. Philosophy sharpens how we spot hidden rigidities, and never proves that the resulting system will work.

---

## 5\. What stands today, what comes next, and how it can fail

A methodology piece earns trust only by keeping implementation, observation, commitment, and conjecture strictly separate. As of 2 December 2026, here is the exact state of each piece:

| Element | Current status | Basis and boundary |
| --- | --- | --- |
| Non-exclusive programmes and atomic investigation leases | **Implemented and tested** | Merged on master; verified by 6 hermetic sandbox tests (concurrent acquisition, conflict refusal, fail-closed damaged leases). Not yet observed over extended autonomous swarm waves. |
| Selective partial contraction &amp; labelled interval contracts | **Observed (VM / formal)** | Prebuilt branchless unified-table consumer beats 4-lane reference 1.7–2.4× across dense corpora on Haswell VM (Rust source: 68 ms → 28 ms, offline build 1,470 ms); Wikidata single-byte fallback obstructed; rotation-family label-split obstruction proved. |
| Transport-geometry investigation | **Observed (VM prototype)** | Merged safe-Rust prototype: \>1M exact finite checks; dense FM splitting refuted (165–325M rank queries vs. 55–75M hops); Wikidata run-space crossover confirmed (1.47–1.50×); backward-gather hot table cuts build 15–29×, beats matched online navigation controls on Wikidata, still 1.9–2.8× behind shipped decoders; strict conjunctive gates failed. |
| Generative perceptual surface &amp; category-free exploratory entry | **Committed direction** | Not yet implemented in the frontier tool. Planned as a compact, advisory projection of existing structured evidence, with no fertility score and no new governance role. |
| Safe early circulation of provisional artefacts | **Committed direction** | Not yet implemented. Must keep clear separation between provisional checkpoints and confirmed or production evidence. |
| Autonomous transversal invention &amp; collective return on spend | **Open empirical hypothesis** | Unproved. Must be tested in real autonomous swarm waves, never assumed from design intent or philosophical coherence. |

How will we know whether this shift works—or merely trades one friction for another? Without creating a new metrics bureaucracy, four observations in upcoming autonomous waves will tell us:

1. **Unscripted problem formation.** Do fresh sessions without a human prompt frame materially distinct hypotheses from exposed gaps, rather than echoing the newest delta?
2. **Non-genealogical reuse.** Do older proofs, receipts, and scoped obstructions re-enter live work across domain walls when a new result shifts their assumptions?
3. **Intellectual density without backlog growth.** Do inquiries yield more reusable operations, falsifiers, and pivots while open claims and pull-request churn stay flat?
4. **Intact scientific discipline.** Do frozen decision rules, negative verdicts, exactness checks, and finite budgets catch attractive errors before they spread?

If the first three fail, or the fourth ever slips, the record will show it and we will change course. For anyone else building multi-agent research workflows, the transferable rule is simple: **freeze the evidence and the write locks, never the horizon of questions.** Keep your invariants hard enough that partial work can be trusted cold, then expose the concrete tensions in your evidence so independent participants can invent the next problem themselves.

---

**Sources:**

- **Owner direction and journal sequence (2 December 2026):** [verbatim owner direction](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-problem-formation-blog-direction.md>); [adaptive rhizome and capability research](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-adaptive-rhizome-capability-research.md>); [rhizome and transversal research](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-rhizome-transversal-research.md>); [rhizome, horizon and sensate backpressure](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-rhizome-horizon-and-sensate-backpressure.md>); [rhizomorphous research assemblage](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-rhizomorphous-research-assemblage.md>); [intensification and intellectual effervescence](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-intensification-and-intellectual-effervescence.md>); [becoming-intense and molecular swarms](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-becoming-intense-molecular-swarms.md>); [transport compressibility](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-transport-compressibility.md>).
- **Implemented acquisition mechanism and operational rules:** [PR \#2263](<https://github.com/lmmx/mibz2/pull/2263>) ([claim](<https://github.com/lmmx/mibz2/blob/master/frontier/claims/adaptive-research-acquisition.toml>), [delta](<https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-adaptive-research-acquisition.md>), [`frontier/tools/frontier.py`](<https://github.com/lmmx/mibz2/blob/master/frontier/tools/frontier.py>), [`tests/test_frontier.py`](<https://github.com/lmmx/mibz2/blob/master/tests/test_frontier.py>)); [capability research guide](<https://github.com/lmmx/mibz2/blob/master/frontier/CAPABILITIES.md>); [sensate backpressure](<https://github.com/lmmx/mibz2/blob/master/frontier/sensate-backpressure.md>); [editorial coverage policy](<https://github.com/lmmx/mibz2/blob/master/frontier/EDITORIAL.md>) and [PR \#2042](<https://github.com/lmmx/mibz2/pull/2042>).
- **Mathematical and experimental evidence:** [exact labelled-interval composition](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-12-01-labelled-band-composition.md>); [selective partial contraction](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-12-02-selective-partial-contraction.md>) ([PR \#2257](<https://github.com/lmmx/mibz2/pull/2257>)); [near-Monge slab partitioning](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-12-02-cutting-the-bwt-into-cache-sized-slabs/index.md>); [transport geometry of the inverse BWT](<https://github.com/lmmx/mibz2/blob/master/frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md>) ([PR \#2264](<https://github.com/lmmx/mibz2/pull/2264>), [delta](<https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-transport-geometry-word-intervals.md>)).
- **Prior series context:** *Letting go* — [I. From coordinator to custodian](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-12-01-letting-go-1-from-coordinator-to-custodian/index.md>), [II. Things fall apart](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-12-01-letting-go-2-things-fall-apart/index.md>), [III. The shape of the work](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-12-01-letting-go-3-the-shape-of-the-work/index.md>), [IV. The stigmergic turn](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-12-01-letting-go-4-the-stigmergic-turn/index.md>), [V. The splendour of the short-term Idea](<https://lmmx.github.io/mibz2/pr-preview/pr-2266/blog/2026-12-01-letting-go-5-the-splendour-of-the-short-term-idea/index.md>).
- **Philosophical and algorithmic references:** Gilles Deleuze and Félix Guattari, *A Thousand Plateaus: Capitalism and Schizophrenia*, trans. Brian Massumi (Minneapolis: University of Minnesota Press, 1987), Introduction: Rhizome, pp. 5, 22–25, and Plateau 10 ("1730: Becoming-Intense, Becoming-Animal, Becoming-Imperceptible…"), pp. 241, 275, 292, 303; Gregory Bateson, "Bali: The Value System of a Steady State" (1949), in *Steps to an Ecology of Mind* (1972), p. 121; Paolo Ferragina and Giovanni Manzini, "Opportunistic Data Structures with Applications", *FOCS 2000* (FM-index).
