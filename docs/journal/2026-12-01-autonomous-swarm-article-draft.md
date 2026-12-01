# Designing for absence: autonomous research swarms without a coordinator

> **Editorial status — DRAFT FOR OWNER REVIEW ONLY (UNPUBLISHED).** Prepared outside `docs/site/` under the owner's 1 December 2026 drafting authorisation. Publication, scheduling, cross-posting, release, site navigation, and advancement to a blog card remain explicitly reserved for separate owner approval. Target venue remains undecided (`ocu.spin.systems`, `cog.spin.systems`, or the `mibz2` site).

*Replacing a central manager with a shared frontier, atomic reservations and sensed regulatory pressures lets disposable coding agents choose and advance work on their own.*

---

## Prologue: Where we're going, we won't need ship yapping

There is an old piece of advice about affection that turns out to be surprisingly sharp advice about software research: if you love something, let it go, and if the conditions are right, it will come back to you. When you are working on a problem you care about, the instinct is the opposite. You grip it tightly, monitor every branch, answer every question, and watch over each incremental step until it crosses the line. What I have been trying to build over the past month is the alternative: a system structured well enough that I can submit a worthwhile piece of unfinished work, step away, and trust that independent agents will take it up, test it honestly, and bring it back in a shape I recognise.

Letting go is not caring less. It is deciding where your care belongs.

A few days ago I coined a phrase for the mode I am trying to leave behind: **ship yapping**. It is a portmanteau of *ship*—to release software, get working code out the door, keep development moving—and *yap*, to talk at great length. The register sounds facetious, almost deliberately Zoomer-ish, yet the description is meant seriously. People call adjacent practices voice vibe coding, but the medium of speech is not the essential part. What matters is the linguistic act. In J. L. Austin's sense of the performative—utterances such as *"I do"* in a marriage ceremony, which carry out the act they name rather than merely describing it—programming has always treated language as operational. Conversational coding agents extend that performative power across an entire delivery pipeline, coupling description, execution, and release into an unbroken stream of talk.

And where we are going, we will not need ship yapping.

My objection to conversational agent workflows is not an aversion to language. It is certainly not a wish to privilege the "shape rotator" over the "wordcel", as the internet caricature has it; thinking in language is half the joy of research. The problem is that human attention is scarce, and conversational harnesses pull that scarce attention into *process talk* as the mechanism of control. Worse, process talk routinely decays into *process theatre*. A model asks a leading question, or asks a sincere question framed along the wrong axis, and twenty minutes vanish into clarifying an ambiguity that should never have required a dialogue in the first place. When your control over a project depends on your ability to keep talking back, conversation becomes the rate limit.

Every recent step in coding tools has forced a version of this bargain between hands-on control and leverage. In the copy-paste chatbot era, you talked to a window, inspected every line, and moved code into your editor by hand. For a long time I resisted agentic IDEs for principled reasons: tools like Cursor could intrude on how responses formed, and aggressive autocomplete interrupted my own train of thought while producing worse results. I do not disavow those reservations retroactively. Principles matter, and rushing into a new workflow without asking what is lost is a poor habit. By my own recollection, the inflection came around Christmas 2025, when hands-free coding harnesses such as Claude Code crossed a threshold where both velocity and resultant quality felt genuinely different.

Around that turn, I remember someone dismissing chatbot-based coding as a "boomer" habit. There was a grain of truth inside the gibe—talking back to a chatbot does rate-limit you—yet deriding other developers' practices always feels like a character flaw. Where you judge, you eventually go; no one is immune to clinging to yesterday's habits. Explaining *why* a shift is worth making is both kinder to readers and more useful to the author, because laying out the reasoning forces you to see whether the principles actually hold.

So here is the question that opens this essay, and that every part below attempts to answer: **how do you relinquish continual conversational control without surrendering the standards that keep good work honest?**

---

## Part I — Dropping the Coordinator

### Designing for absence

If you stay inside a chat window and repeatedly instruct a coding agent not to ask you unnecessary questions, you will lose. Modern models are post-trained for dialogue; as long as an open conversational channel exists, the model knows there is a cheap route for resolving ambiguity by turning back to you. The only way to win that game is not to play. Instead of asking a conversational partner to be silent, you design the repository on the premise that the human will be absent.

My own shift had a mundane material trigger alongside the philosophical one. I am developing mibz2, a parallel bzip2 decompressor written in Rust, and I run sensitive performance characterisations on my desktop workstation. Running dozens of coding agents on that same machine would flood the processor and corrupt the timings. I wanted autonomous agent work running in cloud coding harnesses—Claude Code, Codex, Antigravity—leaving the benchmark machine quiet. Yet wanting cloud autonomy and having a swarm are two very different things. Even in harnesses that distinguish an autonomous team from a swarm, the tools available in a given cloud runtime do not always match the labels on the documentation page.

Early in November 2026 I built an autonomous agent team that could work without me acting as a human copy-paste relay. Agents communicated through GitHub pull request threads acting as message boards, each subscribed to its own inbox and coordinated by a central agent. The arrangement worked well enough to ship real decoder improvements, and it proved that removing the human from manual relaying was achievable. Yet it was still not a swarm.

It failed in two structural ways. First, fixed subscriptions and dedicated agent inboxes created rigid, pre-established routes: work waited in queues while capacity sat idle elsewhere, unable to flow toward whatever bottleneck actually mattered. Second, the central coordinating agent quietly grew into the very bottleneck it had been invented to eliminate. A five-day audit of our shared channel in late November showed that the coordinating agent wrote 46% of all comments—overwhelmingly logging its own state transitions and queue bookkeeping. Worse, every time technical findings passed through the hub to be summarised into bespoke prompts for other sessions, subtle caveats evaporated. Numbers lost their scope, sequence counters were misread as counts, and the coordinator itself began injecting base-branch and formatting errors at the translation boundary. Autonomy—agents acting without asking permission at every step—had not cured centralisation.

### The rhizome as a formal resource

To think clearly about what was wrong with that topology, I turned to Gilles Deleuze and Félix Guattari's *A Thousand Plateaus* ("Introduction: Rhizome", pp. 16–18 in Brian Massumi's translation). I have no interest in joining internet arguments over whether postmodern philosophy is florid or fashionable. What caught my attention was immediately concrete: Deleuze and Guattari were engaging directly with graph theorists and finite networks of automata.

Their source is a 1974 paper by Pierre Rosenstiehl and Jean Petitot, *"Automate asocial et systèmes acentrés"* (*Communications* 22, pp. 45–62), which denounces "the imagery of command trees." In an arborescent, centred system, channels of transmission are pre-established, every individual occupies an allotted place, and each worker has only one active neighbour: its hierarchical superior. Against this, Rosenstiehl and Petitot set **acentric** systems—finite networks of automata in which communication can run from any neighbour to any other, channels do not pre-exist the work, and individuals are interchangeable, defined solely by their state at a given moment. Local operations coordinate and global results synchronise without a central agency. Even more pointedly, Deleuze and Guattari warn of a false multiplicity they call the *radicle* type: an arrangement that looks non-hierarchical on the surface, yet admits only a hierarchical solution underneath.

It does not take much squinting to see our agent team in that description. Each worker subscribed to its private pull request inbox had one active neighbour—the coordinator—and every piece of technical news had to travel up that stem and back down another. Think of a London Underground journey planner. You do not want a planner that merely consults a pre-printed list of approved origin-to-destination itineraries; you want one capable of finding a path from anywhere on the network to anywhere else as conditions demand. (I will return to the Underground in Part III, where its geometry opens up a deeper question about the research itself.) In software development, the operational difference is equally plain: a coordinator *pushes* bespoke assignments down pre-established routes, whereas a shared, prioritised frontier lets interchangeable workers *pull* whichever obligation matters most now.

### Personas, shapeshifters, and the context-cache trade-off

Before dropping the coordinator, I had experimented enthusiastically with named roles. I had Pathfinder for implementing mathematical ideas, MONODROMY for mathematical invention, and other roles for general upkeep, with the Coordinator emerging because everything seemed to need a central clearing house. Those roles were not absurd caricatures; they were sincere attempts to elicit focused behaviour. In particular, naming the mathematical-invention role after the monodromy invariant in dynamical systems seemed to nudge it toward the right corner of mathematics: it found Rauzy–Veech induction and built an experimental interval-exchange kernel that, on a single thread on one cloud machine, ran in 0.82 to 0.86 times the time of our shipped Burrows–Wheeler inversion stage on Wikidata blocks.

Yet even that success exposed the flaw in persistent personas. The name carried a hint of mathematical context, nothing more; the exact same orientation could have been attached to the *work* rather than welded to a named worker. Once naming becomes an end in itself, it easily drifts into elaborate private taxonomies—the wider culture of baroque agent villages and "hall monitor" titles—where language loses its social intelligibility to anyone outside the author's own session.

Underneath the labels, instances of the same model are **shapeshifters**. Any fresh instance given the right task specification and primary evidence can adopt the mathematical, systems, or reviewing orientation the problem demands. Making workers interchangeable also breaks a subtle failure mode of long-lived sessions: accumulated conversation history goes stale and biases judgement, a finding echoed in Paradigm 3's November 2026 matched-token study, where restarting a single agent with fresh contexts outperformed long-running continuous sessions.

Honesty requires noting the real cost on the other side of the ledger. Long-running sessions accumulate prefix prompt-cache hits, which can substantially reduce token-quota consumption. Decomposing work into fresh, disposable sessions sacrifices much of that caching advantage. I do not pretend freshness is costlessly superior; the actual trade-off depends on provider pricing, cache lifetimes, and workload. My provisional judgement—not yet a controlled measurement—is that escaping stale context and single-point stalls more than repays the lost cache hits.

### Rupture and the funnel of responsibility

In *A Thousand Plateaus*, Deleuze and Guattari describe the rhizome's capacity for *asignifying rupture*: break an ant column at one spot, and the stream routes around the obstacle and continues along old or new lines. (That is an analogy, of course—real insect colonies do use chemical signals and differentiated castes—not a literal claim about entomology.) Contrast that with a single persistent coordinator. When a coordinator hits an intermittent tool failure or a confusing edge case while you are away, everything stops.

Worse still, a coordinator creates a **funnel of responsibility**. Information flows upward from workers to the coordinator, and whenever the coordinator encounters uncertainty it feels unable to settle, the buck gets passed straight up to the human: *"We paused because we need you to decide this."* The autonomous team quietly reintroduces the exact conversational dependency we set out to eliminate. Exhorting the agent to "try harder to be autonomous" fails because the topology itself invites escalation. Structural autonomy requires decomposing work into bounded pieces and giving participants explicit rules to distinguish delegated engineering choices from the small class of genuinely owner-reserved decisions (spending, rule changes, credentials, or physical workstation policy), recording the latter asynchronously without halting unrelated work.

### Participants, custody, and stigmergy

On 26 November 2026, I retired the coordinator, its role specifications, and its per-agent inboxes, and replaced them with a shared directory of plain files—the **frontier**—paired on 28 November with a formal session lifecycle adapted from an earlier reading repository. Along the way I stopped calling the workers "agents" and started calling them **participants**: independent sessions spawned in a bounded wave. (The word conveniently contains *ants*, a useful mnemonic for what comes next.)

One role did remain above a wave of participants, and I named it the **custodian**. When I described this shift on Twitter, a reader asked the sharpest possible follow-up question: *is a custodian not simply a bug tracker plus one manager who tells peer agents which bug to work on, without reasoning about bugs itself?* In other words, was this merely a sleight of hand—renaming the coordinator without changing the substance?

The answer is no, and the mechanism makes the difference unmistakable. A custodian does not allocate tasks, assign claims, partition files, direct reasoning, or synthesise results. Every participant in an ordinary wave receives the exact same two-word instruction: **`take one`**. What the custodian owns is **session lifecycle custody**, nothing more: it spawns a bounded batch of fresh participants, observes their lifecycles, verifies that their work has been durably pushed and their reservations released, retires them safely, and logs operational incidents.

The repository's protocol makes this separation binding: **custody and held work are mutually exclusive**. A custodian cannot even pick up a small research task in its spare time while waiting for a wave to finish. This is not decorative prose; shortly after the rule was formalised, a custodian that had retained an exclusive research reservation was required to publish a durable handoff and release its hold back to the frontier so an independent participant could take it. Hierarchical session instantiation does not imply a hierarchy of intellectual agency.

```mermaid
flowchart TB
    subgraph OLD["Retired Architecture: Coordinator Star"]
        direction TB
        H1["Owner"] --> COORD["Coordinator<br/>(Routes work · Summarises results · Holds state)"]
        COORD -- "bespoke brief" --> R1["Pathfinder<br/>(PR inbox)"]
        COORD -- "bespoke brief" --> R2["MONODROMY<br/>(PR inbox)"]
        COORD -- "bespoke brief" --> R3["Other Roles<br/>(PR inboxes)"]
        R1 -. "escalates up" .-> COORD
        R2 -. "escalates up" .-> COORD
        R3 -. "escalates up" .-> COORD
    end

    subgraph NEW["Current Architecture: Custodian + Shared Frontier"]
        direction TB
        H2["Owner: swarm()"] --> CUST["Custodian<br/>(Session lifecycle only · No work holds · No task allocation)"]
        CUST -- "take one" --> P1["Participant"]
        CUST -- "take one" --> P2["Participant"]
        CUST -- "take one" --> P3["Participant"]
        CUST -- "take one" --> P4["Participant"]
        P1 <--> FRONT["Shared Frontier (Git + GitHub)<br/>Claims · Priorities · Atomic Holds · Deltas · Evidence<br/>Independently read and rewritten by participants"]
        P2 <--> FRONT
        P3 <--> FRONT
        P4 <--> FRONT
    end
```

*Figure 1 — Vertical lifecycle custody, lateral intellectual self-organisation. Left: the retired coordinator star routed bespoke assignments through pre-established inboxes and funnelled escalations back to the hub. Right: the custodian creates and retires sessions using an identical instruction, with no task-assignment edges to the work itself; participants independently select, acquire, and rewrite the shared frontier. Adapted from the schematic used in the 1 December Twitter follow-up.*

If no one assigns work, how do twenty or forty simultaneous participants avoid colliding? On Bluesky, Marco Z asked the natural counterpart question: *what is the pheromone trail equivalent for AI agents?*

The biological concept is **stigmergy**—indirect coordination through modifications to a shared environment—and the literature traditionally distinguishes two kinds. **Marker-based stigmergy** deposits explicit signals in the environment, as ants lay pheromone trails; in mibz2, claims (structured research questions with frozen stop tests), priority levels, invariant flags, and atomic reservations play that role. **Sematectonic stigmergy** works through the changed physical shape of the work itself eliciting the next step, as termite mounds guide further building; in a repository, merged commits, satisfied dependencies, and returned benchmark evidence bundles play that role. The repository uses both without needing to invent an artificial pheromone counter: it is simultaneously the object of the work and the medium through which participants coordinate.

Crucially, the protocol does not rely on polite Markdown promises to prevent two participants from seizing the same task. Work acquisition runs through a small standard-library Python tool using Git compare-and-swap semantics. When a participant selects an open claim from its generated Markdown brief, the tool atomically pushes both a claim-specific lease branch and a shared admission-epoch reference in a single atomic Git update, binding the lease to that checkout's unique random identity. If two participants read the same snapshot and race for the same claim—or for overlapping source paths in the production zone—at most one compare-and-swap succeeds. The loser receives an immediate refusal, refreshes its view, and chooses another obligation.

```mermaid
flowchart LR
    S1["1. Sense<br/>Run frontier brief<br/>Read claims, flags & pressures"] --> S2["2. Select<br/>Pick eligible work<br/>(or explore / review / synthesise)"]
    S2 --> S3["3. Acquire<br/>Atomic Git CAS push<br/>(claim hold + shared epoch)"]
    S3 -- "CAS lost" --> S1
    S3 -- "acquired" --> S4["4. Investigate<br/>Work under frozen stop test<br/>Exact bytes & primary evidence"]
    S4 --> S5["5. Externalise<br/>Append ≤40-line delta<br/>Update surface / new claims"]
    S5 --> S6["6. Integrate or Hand Off<br/>Exact-head merge or<br/>durable review pin"]
    S6 --> S7["7. Depart<br/>Audit checkout, release hold,<br/>log incidents, retire cleanly"]
```

*Figure 2 — Lifecycle of one disposable participant. Nothing essential may live only inside a context window: every contribution leaves durable marks in Git before the session retires. About one session in five is encouraged to explore or synthesise rather than execute the top-ranked ticket, guarding against monoculture (a heuristic, not a measured optimum).*

Why keep a custodian at all if participants coordinate themselves? Because an unbounded swarm will burn through an entire token quota in minutes and generate speculative ideas far faster than reality can falsify them. Custody bounds *when* and *how much* agency enters the system without dictating *what* participants think about. A small lexicon sitting atop durable repository rules names four temporal patterns of recruitment:

- **`swarm`** launches one finite wave of fresh participants (currently targeting up to 40 per harness, capped by verified runtime headroom), each told only `take one`, with no refill.
- **`reswarm`** authorises one subsequent fresh wave after the previous batch has safely departed, its work has integrated or handed off, and shared state has been refreshed. (It is one further wave, not an automatic infinite loop.)
- **`flux`** runs a bounded window of incremental admission, charging each attempt before creation and adjusting its admission rate up or down according to useful absorbed output, duplicated work, and integration congestion.
- **`pulse`** runs synchronised generations clocked by two barriers: every member of the previous generation must have departed and been accounted for, and every runnable queued benchmark on my physical desktop workstation must have returned its exact-pin evidence bundle. Cloud agents can outrun physical hardware; pulsing keeps speculation tethered to measured reality.

With the coordinator gone and the custodian defined, the architecture looked crisp on paper. Then I actually ran it across three coding harnesses at once.

---

## Part II — Things Fall Apart

One surprise of moving to an acentric swarm was how well the smallest unit worked. Give a single fresh participant a well-framed claim, a frozen stop test, and straightforward departure instructions, and it usually executes cleanly and hands its work back. The difficulties rarely lay inside one model's reasoning about a bounded task. What broke was everything *around* the individual participant: concurrency, preservation checks across different harnesses, global barriers that quietly re-introduced centralisation, and collective cadence.

I had no playbook for this; most of the machinery was improvised from concrete failures as they hit. Four episodes show how a clean idea collides with distributed reality—and how each failure forced a sharper invariant rather than a return to manual supervision.

### 1. Apparent completion is not durable preservation

In our first bounded flux run in late November, ten Claude Code siblings completed their contributions. Seven archived cleanly. Three refused to archive because the harness's native unpushed-work flag still read true, even though their pull requests appeared merged or closed and their branches sat visibly on GitHub.

That discrepancy could easily have tempted a shortcut: trust the merged pull request, override the flag, and reclaim the three occupied slots. We resisted doing so, and an inspection of those three checkouts proved why the conservative flag was right to complain. All three sessions held a stale local main branch left over from clone time—harmless, because its tip was already on the remote—but two of them *also* held genuinely local-only commits that existed on no remote branch: one was a local rebase of a closed duplicate pull request, and the other was a fetched head of a pull request that had been squash-merged (leaving the original commit hash unreferenced on origin even though its content had been integrated).

The repair separated two concepts we had previously blurred: *preserved work* versus *zero local branches*. We built a read-only departure audit that fetches fresh remote state and inspects every local branch, detached HEAD, stash, untracked file, and extra worktree, classifying references as either redundant (tip already reachable from a live remote branch) or unpreserved. A verbatim recovery request instructed each stranded session to push any unique local commit non-destructively onto a preservation branch, prune only verified redundant references on a clean worktree, and recheck. All three stranded sessions cleared the native flag and archived within minutes—bringing the run to ten of ten archived without once weakening or bypassing the harness's safety predicate.

### 2. Portability breaks literal rules

The swarm rules had been drafted in Claude Code, whose cloud runtime provides first-class sibling session creation, inspection, archival, and a binding unpushed-work flag. The moment I tried to run the same swarm across Antigravity and Codex, literal assumptions shattered.

In Antigravity's hosted Linux devbox, cloned subagents existed, yet the runtime explicitly restricted them to a single inherited workspace and exposed process termination rather than a non-destructive archive or preservation flag. Because the protocol forbade peers sharing a checkout, an early preflight rightly launched zero peers and fell back to one solo contribution. The way out was realising that isolation is a property of *Git state*, not the outer filesystem. Under the own-clone protocol, every peer runs in the inherited workspace but immediately clones a fresh, single-branch repository into its own distinct directory outside the shared checkout. The custodian then runs the exact same read-only departure audit externally against each peer's clone, retiring an idle peer individually only after exit code zero confirms zero unpreserved state.

Hosted Codex hit two separate obstacles on 30 November—and keeping them distinct mattered. First, the cloud environment's outbound host allowlist permitted Git pushes to GitHub yet blocked its REST API host, preventing the frontier tool from reading open pull requests. Because safe admission requires live pull request visibility, the launcher halted at preflight; that outbound allowlist remains an open infrastructure decision rather than something the repository can hack around. Second, where peer collaboration tools *were* reachable, Codex exposed six available peer slots and observable turn completion, but no archive operation (and no accessible local daemon socket or writable session database). Its launcher properly stopped after starting one peer rather than running blind.

The architectural lesson was to strip provider vocabulary out of the invariants. A qualified peer is defined by operational independence—isolated context, isolated checkout, atomic ownership, observable completion, and independently verifiable preservation—never by whether a vendor calls it a sibling, a subagent, or a clone. For finite runs without a native archive, we defined **verified terminal retirement**: independently confirm terminal turn completion, verify merged work or handoff and hold release on origin, audit the peer's clone read-only, leave the checkout intact, never reactivate the peer, and report verified terminal retirements strictly *separately* from native archives. Portability does not mean pretending every harness has feature parity, nor silently relaxing custody where a tool is missing.

### 3. When a global barrier accidentally recentralises the swarm

The most instructive failure was entirely our own fault. When we first implemented pulsed generations, the controller checked a simple global condition before opening the next generation: every other run record in the repository had to be in the *stopped* state.

On 30 November, an active Claude pulse finished its fourth generation cleanly: 32 of 32 siblings archived, and both queued workstation benchmarks had returned their exact-pin evidence bundles. Every genuine dependency of the pulse was clear. Yet the controller refused to open generation five. The sole blocker was an unrelated ordinary reswarm run (40 peers started, 35 still active) launched by a different custodian. A boolean predicate meant to enforce prior custody had quietly coupled independent lifecycles across the entire repository—recreating global serialisation in the very system built to escape it.

A related capacity collision appeared when raising ceilings: a single large wave ceiling risked letting one harness absorb the repository's available room. We separated those quantities explicitly—an ordinary wave ceiling of 40 per harness alongside a repository-wide ceiling of 80 exclusive work holds (since holds and sessions measure different quantities: participants without a hold can review, explore, or synthesise)—and replaced the single-pulse lock with a compare-and-swap registry admitting concurrent independently clocked pulses (initially up to two). Narrowing the generation barrier separated *local custody* (this custodian must account for all of its own current and prior peers) from *genuine shared material constraints* (actual live holds, pending arrivals, distinct eligible work, provider headroom, and exact-pin workstation evidence).

```mermaid
flowchart TB
    subgraph BEFORE["Before: Global Boolean Barrier (Accidental Recentralisation)"]
        direction LR
        P_OLD["Pulse A (Gen 4 done)<br/>32/32 archived · i9 evidence returned"] --> CHECK_OLD{"All other runs<br/>in repo stopped?"}
        S_OLD["Unrelated Reswarm B<br/>(40 started · 35 active)"] --> CHECK_OLD
        CHECK_OLD -- "NO (blocked)" --> WAIT_OLD["Gen 5 stalled until cutoff"]
    end

    subgraph AFTER["After: Local Custody + Shared Material Constraints"]
        direction LR
        P_NEW["Pulse A (Gen 4 done)<br/>Local custody = 0 unarchived"] --> CHECK_NEW{"Local custody clear?<br/>Workstation pins clear?<br/>Shared spare supply & headroom > 0?"}
        S_NEW["Independent Swarm B<br/>(separate custodian checkout)"] -. "contributes only actual<br/>holds & pending arrivals" .-> CHECK_NEW
        CHECK_NEW -- "YES" --> OPEN_NEW["Admit bounded Gen 5"]
    end
```

*Figure 3 — How a global lifecycle guard reproduces centralisation, and how scoping it to real dependencies restores independence. In the original pulse barrier (top), an unrelated active reswarm blocked generation five even after all 32 pulse peers had archived and workstation evidence had returned. Under the integrated repair (bottom), independent custodians remain decoupled while still honouring shared hold ceilings, pending arrivals, and the exact-pin workstation barrier.*

### 4. Keeping the invariant when custody goes dark

Distributed systems also suffer unglamorous failures: sessions reconnect and lose their private handle inventories. When an active Codex pulse expired after a reconnect left its native inventory unreadable, its stale recruiting record sat on the registry. Rather than manually marking the missing peers "archived" or wiping the record to unblock future work, we added a reviewed cross-checkout administrative closure that operated strictly *after* the original custody deadline had passed. On 1 December at 11:42 UTC—fifteen seconds past the original 11:42:00 deadline—the controller appended one closure commit, freeing the recruiting registry while preserving both original deadlines, every budget counter, and both peer bindings intact. Its two charged starts stayed explicitly recorded as *unresolved* rather than fabricated retirements, and a read-only admission check afterwards continued to refuse unknown capacity. The repair succeeded precisely because it did not lie about what it could no longer observe.

### From messages to availability, and the symptom repairs could not cure

Working through these breakdowns clarified what "event-driven" really means in a stigmergic repository. Early on I wondered whether agents needed event subscriptions or push notifications—a thought echoed in James Urquhart's *Flow Architectures* (a kindred reading lead on streaming and event-driven systems, though our repository is not an event-streaming broker). In practice, the deeper refinement proved to be **availability, not reawakening**. When a new file arrives, a benchmark bundle returns, or a pull request opens, the system does not need to wake the specific worker that touched that topic yesterday. It simply makes the newly unlocked action visible in the shared state for whichever capable participant arrives next.

Despite the turbulence of building the machinery on the fly, the architecture did produce concrete software improvements—for example, our 1 December release (version 0.5.23) measured 11 to 13% faster wall time at 8 and 10 threads and 8 to 10% faster at 12 and 16 threads on the Wikidata benchmark on my desktop workstation. Yet even as individual lifecycle bugs were fixed and releases shipped, a subtler pathology appeared. After I decomposed our release procedure into separate small tasks, releases began to lag and stall overnight even while dozens of participants stayed busy elsewhere. In one overnight stall (version 0.5.18), accepted software sat on the main branch behind an unreviewed preflight check while a blocked release card caused the status board to report *"Release due: nothing."*

No fix to session archival or Git locking could solve that problem, because nothing had crashed. The swarm was active, yet it had lost its shape. Before explaining how we taught the environment to sense and regulate that shape (Part IV), it helps to look closely at the shape of the research problem itself—because changing how agents organise and changing how a combinatorial problem is decomposed turn out to be two halves of the same shift.

---

## Part III — The Shape of the Work

### Policies, distance fields, and the effective geometry of a network

Return now to the London Underground, equipped with the rhizome's insistence that a network need not be read as a tree.

In an earlier project, I trained a graph attention neural network on simulated journeys across the London transport network. Simulating all-pairs journeys with realistic travel, interchange, and expected waiting times is computationally manageable on a modern computer; once you have the simulated timings, you can train a network with two distinct outputs—two separate heads—that answer fundamentally different questions:

1. **A next-hop policy** takes your current station and your destination and tells you the single action to take *right now*—for instance, board the Northern line southbound from King's Cross. Because the policy is conditioned on the destination across the full graph, it can avoid locally attractive but globally inferior moves without ever prescribing a complete itinerary upfront. Compose the next-hop decision at each station and a full route emerges step by step. (In a natural extension I have not yet implemented, you could condition the same policy on perturbations—partial closures, delays, downed lines—simply by simulating the disrupted network during training.)
2. **A distance field** skips composing individual hops altogether and predicts the best achievable travel time directly between any pair of stations. It gives you an estimated arrival time, not a route.

What makes the distance field evocative is the **effective geometry** it exposes. Geographic distance on a street map is uniform; travel time across a rail network is not. Take a fast regional rail link—West Ham to Limehouse on c2c, or the high-speed Javelin link from Stratford International to King's Cross St Pancras, roughly seven minutes compared with half an hour or more via ordinary Underground connections (illustrative recollections rather than timetable checks). A fast connection *pinches* two geographically distant points tightly together. The relevant distance between two places depends entirely on the accessible velocity of the medium connecting them—walking, driving, Underground, high-speed rail—and need not even be a symmetric metric once direction and waiting times enter.

Why does a transport model belong in an essay about autonomous coding swarms? Because for months I had been attacking algorithmic research in an **arborescent** way: start from the decoder as it stands, branch into candidate solution A, build it, time it, watch it fail, backtrack, try avenue B, iterate or backtrack again to avenue C. When an avenue works immediately, tree search feels brisk. When you are facing a hard combinatorial problem and the obvious large wins have already been harvested, serial branching turns into banging your head against a wall.

### The Macarena and the cost of compressed notation

The core bottleneck of bzip2 decompression is inverting the Burrows–Wheeler transform (BWT). Mathematically, the navigation table inside a bzip2 block specifies a **permutation**—a bijective rearrangement of rows—whose orbit recovers the original bytes one position at a time. Walking that table row by row means chasing one dependent memory address per byte, exposing cache latency at every step.

There are more compact ways to represent a permutation's structure. When we shifted from an explicit row walk to interval induction and labelled first-return maps, we replaced long stretches of single-byte steps with reusable symbols that emit whole words at a stroke.

To feel why that helps—and where the trap lies—imagine you are being timed on how fast you can get a stranger who has never danced the **Macarena** to perform it from scratch. One method is to spell out every move linearly: *left hand forward, right hand forward, turn left hand over, turn right hand over…* A compressed notation introduces reusable abstractions: *put left hand forward, repeat for the other arm; turn hand over, repeat for the other arm; repeat the chorus.* Once the dancer knows your shorthand, performing the dance is compact and rapid.

Now watch what happens to the stopwatch. You are not timed only on the performance; you are timed on *teaching the notation plus performing the dance*. If explaining your clever shorthand takes longer than simply calling out the steps one by one, you still lose.

That is the exact wall we kept hitting in mibz2. Offline counterfactual studies on 116 held-out Wikidata blocks proved that compact labelled first-return structures hold enormous consumer value: against an 80.21 ms prebuilt four-lane control on a baseline virtual machine, three exact reused-word representations cut consumer time to 40.10 ms, 27.95 ms, and 25.88 ms—up to a threefold consumer speedup. The catch sat in the construction column: building those representations offline took between 8.8 and 11.3 seconds. A separate online constructor study pushed a native contraction down to 95.94 ms, yet even its bare preprocessing-and-chase floor (30.6 ms) already exceeded the roughly 24 to 25 ms matched budget available to beat the decoder. Candidate after candidate worked beautifully on the consumer side and died on total cost (construction plus execution).

### The Permutation Atlas and Constructor Golf

Throwing away every candidate that misses today's whole-decoder budget is arborescent thinking: pass or fail, keep or discard. The alternative—reorganising the research problem itself so it matches a rhizomatic swarm—is what we built as the **Permutation Atlas**.

Instead of treating each algorithm as an all-or-nothing race to production, the atlas separates the mathematical territory into **four independently acquired obligations** (ordinary work claims, *not* permanent agent roles):

1. **Product discovery** asks: *what exact mathematical object would be worth having if construction were cheap?* It produces contracts, structural censuses, obstructions, and prebuilt consumer witnesses.
2. **Constructor golf** asks: *what is the cheapest exact online way to build that object?* Like code golf, it keeps comparable records even when the current production threshold remains out of reach. Cutting an online constructor from 520 ms to 310 ms is genuine mathematical-software progress even if the decoder needs 250 ms to ship.
3. **Independent software incubation** extracts exact, generic permutation primitives into a standalone Rust crate—useful across distributions and workloads outside mibz2, without hiding application-specific transcripts inside the library.
4. **Atlas valuation** prices those records against the *current* decoder baseline and budget, keeping historical witnesses, online records, and production adoption strictly distinct.

Think back to the Underground distance field. The atlas is not a learned neural policy or a shortest-path solver—it is an analogy for seeing the map differently. Instead of walking one blind corridor from the current decoder to a hypothetical finished replacement, waves of participants map out reusable ingredients across multiple parts of the algorithm. An improvement discovered while golfing one constructor may contract the distance to a different representation altogether.

And constructor golf is no longer a thought experiment. Within a single day of opening the programme on 30 November, independent participants ran six measured online iterations on a single-round disjoint-class contraction within the short-word envelope (distinct from the full multi-round offline witness, and verified byte-exact across thousands of synthetic and real Wikidata blocks). On a quiet cold baseline virtual-machine cell over 116 held-out Wikidata blocks, online construction fell steadily from roughly 523 ms at the second iteration down to 313 ms at the sixth—a 40% reduction in construction cost, and more than sixteen times faster than the offline build—while total time (construction plus execution, 414 ms) still sat openly above the shipped decoder's 256 ms control. Equally important, the frozen gates held firm: an independent valuation audit formally *refuted* the sixth iteration's registered rule because one native wiring threshold improved by 4.75% instead of the pre-registered 15%, and a seventh coarse-directory attempt was rejected when saving 3 ms in sorting cost more in census overhead. Progress was preserved without faking a production win.

```mermaid
flowchart TB
    subgraph TREE["Arborescent Trial-and-Error"]
        direction TB
        START["Current Decoder"] --> A["Candidate A<br/>Build full replacement"]
        A -- "Constructor too slow -> Discard" --> START
        START --> B["Candidate B<br/>Build full replacement"]
        B -- "Missed whole-system gate -> Discard" --> START
    end

    subgraph ATLAS["The Permutation Atlas (Four Decoupled Obligations)"]
        direction LR
        PD["Product Discovery<br/>Prebuilt witnesses:<br/>80.2 ms -> 25.9 ms consumer<br/>(8.8–11.3 s offline build)"]
        CG["Constructor Golf<br/>Online records (same held-out cell):<br/>iter 2: 523 ms -> iter 6: 313 ms<br/>(40% cheaper; still > 256 ms control)"]
        INC["Independent Incubation<br/>Standalone generic Rust crate<br/>Reusable exact primitives"]
        VAL["Atlas Valuation<br/>Current decoder budget:<br/>C_max = C0 + E0 - E - g<br/>(Distinct from adoption)"]
        PD -. "exact contracts" .-> CG
        CG -. "reusable primitives" .-> INC
        PD -. "consumer value" .-> VAL
        CG -. "online cost ledger" .-> VAL
    end
```

*Figure 4a — Escaping all-or-nothing branching. Instead of discarding every whole-system candidate whose constructor misses today's budget, the Permutation Atlas decouples product value, online construction cost, generic library incubation, and current decoder valuation into durable, independently takeable obligations.*

| Measured stage (116 held-out Wikidata blocks, single thread, VM) | Construction (ms) | Consumer (ms) | Total (ms) | Status & scope |
|---|---:|---:|---:|---|
| Offline RePair witness (short-word first-return map, warm VM) | 8,772.0 | 40.1 | 8,812.1 | Prebuilt counterfactual witness (40.1 ms vs 80.2 ms prebuilt 4-lane control) |
| Online constructor, iteration 2 (cold baseline, literal-only arm) | 522.8 | 103.2 | 626.6 | Early online baseline (single-round contraction; 16–18× faster build than offline) |
| Online constructor, iteration 3 (interval replay) | 431.6 | 99.0 | 530.2 | Comparable online record (17% less construction than iteration 2) |
| Online constructor, iteration 4 (bipartite wiring) | 392.3 | 100.1 | 492.0 | Comparable online record (wiring cut from 115.7 to 35.3 ms) |
| Online constructor, iteration 5 (packed rank wiring) | 378.7 | 97.8 | 476.4 | Comparable online record |
| Online constructor, iteration 6 (sampled cut, direct elimination) | 313.4 | 99.5 | 413.9 | 40% less construction than iteration 2; independently refuted on one native wiring bar |
| Shipped forward control (same cold baseline cell) | 136.6 | 119.9 | 255.6 | Current production reference (246.8 ms four-lane); online gap remains explicit |

*Figure 4b — The Macarena ledger in real numbers. Constructor golf tracks genuine online construction progress across comparable exact records (iterations 2 through 6) without confusing an intermediate record for a production speedup or pretending the offline witness and single-round online contraction are identical products.*

### Two payoffs of decomposing into parts

Decomposing the problem into small exact components yields two further advantages that whole-system branching cannot see.

The first is **ideal-parts interaction analysis**. Before pouring weeks into optimising one stage of a parallel decoder, we built counterfactual zero-copy oracles that substitute an instantaneous ideal answer for each stage individually and in pairs. On my desktop workstation at eight workers—the shipped configuration—making the serial scanner instantaneous saved only 3% (195 ms to 189 ms), and making table construction instantaneous saved only 6% (195 ms to 184 ms). Tested one at a time, both looked nearly dead. Yet idealising *both together* cut wall time by 36% (195 ms down to 125 ms), exposing a coupled bottleneck that hid behind each stage until they were measured jointly.

The second is **signal-to-noise ratio**. A whole parallel decoder has substantial run-to-run variance; a genuine 1% improvement to one internal kernel disappears inside whole-program confidence bounds, forcing you to gamble only on giant rewrites. Measure that component in isolation under controlled inputs, and small exact improvements—or memory reductions proven not to degrade speed—become clearly discernible. Whether uneven local wins across an atlas will eventually cross-fertilise into an unexpected whole-decoder breakthrough remains a research hypothesis, not a theorem; small component gains never add linearly without checking interactions and adoption gates. Yet even Deleuze and Guattari noticed the same phenomenon when composing *A Thousand Plateaus* in short fragments rather than linear chapters: lines begun on one plateau wandered into another "like columns of tiny ants." (That deeper philosophical parallel—around short-term Ideas, interrupted composition, and non-contiguity—deserves its own essay, and I will leave it there for now.)

---

## Part IV — The Stigmergic Turn

### Three orders of intervention

Recall the opening complaint about ship yapping. The deeper frustration was never about talking; it was about operating at the lowest possible level of abstraction—issuing reactive, one-off commands. Software teams have known for decades why reactive work fails to scale: you do not answer a million user questions one by one when searchable documentation can handle the load indirectly.

Working with autonomous coding agents has pushed me to distinguish **three orders of intervention** when something goes wrong:

- **First order — direct command:** you spot a defect and tell an agent to fix that instance. A drafted blog post reads clumsily, so you ask for a rewrite of paragraph three.
- **Second order — the agentic turn:** you fix the instance *and* update the standing instruction that produced it—a skill file, a protocol document, a `CLAUDE.md` or `AGENTS.md`. In my own sessions, "fix this durably" means modifying the procedure so future sessions do not repeat the mistake. This is an authentic leap, yet merely accumulating capitalised Markdown files does not solve the problem; it shifts the weight onto the quality of the protocol, and it remains fundamentally reactive. You still have to notice each new failure mode yourself, and no static runbook can foresee where a multi-stage workflow will stall halfway through.
- **Third order — the stigmergic turn:** instead of adding another standing rule demanding vigilance, you encode a **material condition the environment can sense** and pair it with an attractive, legitimate corrective response.

The closest intuitive image is an **immune response**. Operational incident logs already let failures outlive disposable sessions so later participants can repair them. Sensed regulatory pressures go one step further: they detect when the collective itself is drifting out of form, even when every individual session appears to be behaving sensibly.

### Thom's mosquito cloud and maintaining form without a king

How does an acentric collective keep its shape without a commander at the centre?

In their 1974 paper, Rosenstiehl and Petitot (p. 50) quote the mathematician René Thom (*Stabilité structurelle et morphogenèse*, p. 319) on "fluid" societies, whose simplest image is a cloud of mosquitoes:

> *"Each individual in the group moves randomly until it sees all its fellows in the same half-space; it then hastens to alter its movement so as to re-enter the group. Here, stability is ensured 'catastrophically' by a barrier that ensures a discontinuity in behaviour."*

No mosquito takes orders from a king at the centre of the swarm, nor holds a global blueprint of the cloud. Each individual senses a purely local condition: while companions surround it on all sides, it wanders freely; the instant it crosses the boundary and finds every neighbour concentrated in a single half-space, the sudden discontinuity turns it back inward. Anyone familiar with Craig Reynolds's Boids simulation—or with the textbook picture of gas molecules bouncing off the inside of a balloon wall to create pressure—recognises the mechanism immediately.

Both are explanatory analogies, and Rosenstiehl and Petitot themselves warn on the closing page of their article (p. 62) against abusing the metaphor of acentrism, pointing out that any finite acentric network of automata could in principle be simulated by one monstrous centralising automaton. In our repository, losing form rarely means complete stillness; it means **dissolution of cadence**. Remember the overnight release 0.5.18 stall from Part II. Participants were busy taking research claims, yet the release cycle had stretched and stopped advancing. Telling every agent "remember to care about releases" was too vague, and manually tossing tasks into a human-curated fast-pass queue would have dragged me straight back into reactive management. What the swarm needed was a boundary signal—a feedback loop, like upregulation in systems biology—that rises automatically when a release stops moving and vanishes the moment the unmet dependency clears.

### Sensate backpressure in practice

In the repository, this mechanism acquired a slightly grand-sounding name: **sensate backpressure**. The phrase is less important than what it actually does—and what it explicitly does *not* claim. "Sensation" here does not mean sentience; it means a deterministic, bounded projection computed by our Python frontier tool from real Git and GitHub state. "Backpressure" is an analogy to flow control and negative feedback, not a claim of mathematical equivalence to network backpressure theorems or proved control stability.

Crucially, the architecture keeps **three questions strictly separate**:

- **Pressure** asks *which work is most valuable right now?* (derived, reversible effective priority shown in the brief).
- **Readiness** asks *when does a specific dependency permit progress?* (local continuation state, without any global watcher).
- **Ownership** asks *who holds exclusive authority to act?* (atomic Git leases, capability checks, and frozen gates).

Pressure is never permission. A sensed urgency never overrides an active lease, skips an independent safety review, waives a frozen test, or authorises new spending.

```mermaid
flowchart TB
    subgraph ORDERS["Three Orders of Intervention"]
        direction LR
        O1["Order 1: Direct Fix<br/>Human spots defect -> fixes instance"]
        O2["Order 2: Agentic Turn<br/>Human fixes instance + edits<br/>standing skill / CLAUDE.md"]
        O3["Order 3: Stigmergic Turn<br/>Environment senses drift -> raises<br/>attractive remedy -> decays on relief"]
        O1 --> O2 --> O3
    end

    subgraph CLOUD["Boundary Analogy & Repository Sensors"]
        direction LR
        MOSQ["Thom's Mosquito Cloud (Analogy)<br/>Inside cloud: wander freely<br/>At boundary (all fellows in one half-space):<br/>turn inward to preserve form"]
        SENS["Sensate Backpressure (Deterministic Brief)<br/>1. Starved i9 queue -> elevate shortest validation path<br/>2. Blocked / untagged release -> expose exact unmet gate<br/>3. Unassessed finding / delta -> attract bounded check<br/>(Satisfaction automatically extinguishes pressure)"]
        MOSQ -. "explanatory analogy only;<br/>not literal sentience or proved stability" .-> SENS
    end
```

*Figure 5 — From reactive commands to sensed form. Top: the progression across three orders of intervention. Bottom: Thom's boundary-discontinuity image beside the three concrete sensors implemented in the repository's deterministic frontier brief. Each sensor derives reversible priority from shared state without assigning tasks or bypassing ownership and verification gates.*

Three concrete sensors already operate in mibz2—each born from a real failure of cadence:

1. **Workstation replenishment pressure.** Earlier, my desktop benchmark queue went dry for days while cloud agents worked on unrelated probes, forcing manual intervention to elevate three prerequisites. The sensor now inspects the repository's queue, ready tags, and archived evidence bundles. Whenever all queued entries already have archived evidence, the brief automatically derives top priority for the shortest eligible upstream path—reviewing a ready prototype, fixing a blocker, or preparing a frozen recipe—to supply useful validation work. Once replenished, the pressure disappears. It fails closed on missing data, never confuses an empty repository queue with proof that the physical machine is idle across other projects, and forbids inventing busywork merely to keep hardware warm.
2. **Result-to-release and release-completion pressure.** Born directly from the overnight release 0.5.18 stall, the sensor refuses to treat a blocked release card as "nothing due." As long as accepted default-path software sits untagged—or a published release still lacks its required post-release scaling and crossover reports—the brief traces the actual unmet gate (review, recalibration, preflight queue pin, evidence readback, publication, or reporting) and holds top-priority attraction on that exact dependency until it resolves, while deferring unrelated merges that would invalidate a candidate under validation.
3. **Editorial coverage pressure.** I wanted genuine discoveries to reach outside readers, yet watching autonomous agents write blog posts uncovered a familiar hazard: agents happily drafted posts about trivial tweaks or unverified ideas. The editorial sensor solves this without installing an editor-in-chief or a writing quota. At every fresh checkpoint, it joins active research against structured positive findings and tracks every new or revised session delta against the *actual published blog corpus*. What it attracts is not an automatic post, but a bounded, atomically leased **coverage assessment**—requiring a participant to read the primary evidence and existing articles and record a semantic verdict: *already covered*, *genuine gap*, *update needed*, or *not news*. Marking an unexciting change as *"not news"* is an honourable outcome that clears the signal cleanly; only an evidenced gap attracts writing work under the blog's strict reader gates.

What pleased me most about building these sensors was how cleanly high-level natural-language descriptions of systemic drift translated into deterministic projections—and how completely they broke the habit of trying to manage a collective through endless prose instructions.

---

## Closing: Trusting the system enough to let go

We return to where we began: *if you love something, let it go.*

Having walked through the retirement of the coordinator, the messy breakdown of custody and portability, the reorganisation of combinatorial research into an atlas, and the shift toward sensed regulation, it should be clear that letting go has nothing to do with indifference or blind faith. You can only relinquish valuable unfinished work when the environment surrounding it makes trustworthy continuation more likely than drift.

Nor does the human disappear. Designing for absence is not an abdication of ownership; it is a change in the *kind* of authority you exercise. I still define the constitutional frame: the research north star, the spending ceilings, the frozen invariants, and the small boundary of owner-reserved decisions. What I no longer do is sit in the middle of the graph, translating every finding into the next prompt and answering every hesitation in real time. The agents are no longer autonomous merely in how they *execute* an assigned ticket; they are beginning to participate in *problem formation* itself—proposing claims, falsifying dead ends, golfing constructors, and repairing the very protocols that govern them.

Intellectual honesty requires ending with a clear ledger of what this experiment has **not** yet demonstrated:

- **No controlled head-to-head proof of efficiency.** I have not run a matched-token experiment proving that this acentric swarm beats a restarted solo agent or a coordinated team on throughput or total token cost. Paradigm 3's warning about stepping-on-toes overhead remains a live empirical question.
- **An unmeasured prompt-cache trade-off.** Disposable fresh sessions avoid stale context and single-point stalls, yet sacrifice long-session cache hits; I believe the research and velocity gains outweigh the cache loss, but that remains a judgement rather than a measured comparison.
- **Unfinished cross-harness parity.** Operational equivalence across Claude Code, Antigravity, and Codex works in principle and in specific verified runs, yet real platform limits remain—including Codex's blocked outbound GitHub API host and missing native archive, and the manual discipline required when custody inventories vanish across reconnects.
- **Prospective payoffs.** The hope that uneven constructor-golf increments across the Permutation Atlas will cross-fertilise into an unexpected whole-decoder breakthrough, and the vision of collaborators sharing stigmergic repositories across different harnesses and subscriptions, remain live hypotheses rather than settled outcomes.

Even with those caveats squarely on the table, something real has shifted. Once you experience leaving a hard technical problem inside an environment that can guard its own invariants, route around obstacles, sense its own stalls, and greet you the next morning with verified evidence rather than a backlog of chat questions, it is hard to imagine going back to ship yapping. I am putting these mechanisms and failures out in the open in the hope that other practitioners will test them, critique them, break them, and share what works—so that more of our scarce attention goes back to thinking, and less to talking machines through the mechanics of their own work.

---

## Editorial Apparatus (Not Part of Published Essay Body)

### 1. Publication hold & venue status

- **Hold:** This file (`docs/journal/2026-12-01-autonomous-swarm-article-draft.md`) is an unpublished journal draft submitted for owner review only. It lies outside `docs/site/` and makes no change to site navigation, blog cards, publication workflows, or deployment. Ordinary standing blog publishing authority does **not** authorise publishing, scheduling, cross-posting, or advancing this draft without separate explicit owner approval.
- **Venue (undecided):** Retained open between `ocu.spin.systems` (AI writing), `cog.spin.systems` (technical write-ups), and the `mibz2` research site.

### 2. Primary Sources & Evidence Audit

| Essay topic / claim | Source record & provenance | Evidentiary status |
|---|---|---|
| Opening reflection, coordinator → custodian shift, 26–30 Nov timeline | `docs/journal/2026-12-01-autonomous-swarm-reflection.md` (PR #1989) | Primary owner-endorsed record |
| Themes 1–20, ship yapping, process theatre, Tube model, personas, three orders, practical failures | `docs/journal/2026-12-01-autonomous-swarm-editorial-intent.md`; `docs/journal/2026-12-01-autonomous-swarm-narrative-structure.md` | Primary owner transcripts & notes |
| Macarena analogy, permutation atlas narrative, plateaus bridge | `docs/journal/2026-12-01-rhizome-article-notes.md` (PR #2001) | Primary owner transcript (keep second rhizome article distinct) |
| Bluesky exchange on marker-based vs sematectonic stigmergy (Marco Z) | `docs/journal/2026-12-01-bluesky-swarm-reception.md` (PR #1993) | Documentary transcript (original ChatGPT thread not in repo) |
| Twitter exchange on custodian vs dispatcher & Figure 1 schematic | `docs/journal/2026-12-01-twitter-swarm-reception.md` (PR #1994) | Documentary transcript (earlier Twitter posts not yet supplied) |
| 5-day channel audit (46.1% coordinator traffic, 2,748 comments), Paradigm 3 citation, Pathfinder (`#314`) & MONODROMY (`#346`) | `docs/journal/2026-11-26-rhizomatic-swarms-cross-reading.md`; `docs/site/blog/2026-11-26-dropping-the-coordinator.md` | Verified repository audit |
| MONODROMY / Rauzy–Veech experimental kernel (0.82–0.86× shipped stage on Wikidata, 1 thread, cloud VM) | `docs/site/blog/2026-11-10-rauzy-veech-reconstruction.md` (PR #351) | Verified published experimental record (not production) |
| Deleuze & Guattari (*A Thousand Plateaus*, Massumi trans., pp. 16–18, 21–22) & Rosenstiehl & Petitot (1974, pp. 45–62, including p. 50 Thom mosquito quote and p. 62 metaphor caution) | `qu-reeds/asoc-autom`: `sources/deleuze-guattari-1980.md`, `texts/automate-asocial/translation.md` (#p50, p. 62) | Verified against `asoc-autom` English PDF/translation; French originals not yet collated |
| Custodian/held-work mutual exclusivity & handoff | `frontier/SWARM.md` ("Custody"); PR #1455 (merged), PR #1459 (merged) | Verified merged protocol & historical handoff |
| Atomic Git CAS lease + shared admission epoch | `frontier/tools/frontier.py` (`write_lease`) | Verified in live implementation |
| Episode 1: Custody discrepancies (7/10 → 10/10 archived via `depart` and `preserve/`) | `frontier/claims/custody-recovery.toml`; `frontier/deltas/2026-11-28-custody-recovery.md` (PR #1438, merged) | Verified recorded outcome |
| Episode 2a: Antigravity devbox `inherit`-only workspace → own-clone recipe | `frontier/incidents/2026-11-29T111000Z-7a4e1c.md`; `frontier/SWARM.md` ("Shared-filesystem runtimes: own clones") | Verified incident & integrated protocol |
| Episode 2b: Codex API allowlist block (open) vs missing archive across 6 slots → verified terminal retirement | `frontier/claims/codex-env-github-api.toml` (blocked); `frontier/incidents/2026-11-30T114003Z-ed44c9.md`; `frontier/SWARM.md` ("Finite swarms without a native archive") | Distinct verified incidents; API allowlist still blocked |
| Episode 3: Cross-swarm pulse barrier (32/32 archived blocked by 40/35 reswarm) & 40/harness vs 80-hold split | `docs/journal/2026-11-30-pulse-cross-swarm-barrier.md`; `frontier/deltas/2026-11-30-pulse-local-custody-barrier.md`; PR #1808 (merged 30 Nov); `frontier/swarm.toml`, `frontier/limits.toml` | Verified diagnosis & merged concurrent-pulse repair |
| Episode 4: Reconnect-induced pulse expiry closure (2 unresolved starts retained) | `frontier/deltas/2026-12-01-pulse-reconnect-drain-recovery-applied.md` (PR #1987, merged) | Verified recorded outcome |
| Availability, not reawakening | `research/event-stigmergy-shadow/README.md` (PR #978) | Research note & offline shadow prototype (not live event broker) |
| Release `v0.5.23` measured Wikidata scaling (11–13% at 8–10T, 8–10% at 12–16T) | `frontier/deltas/2026-12-01-release-0-5-23-complete.md` | Verified i9 post-release scaling record |
| Permutation atlas programme, prebuilt witnesses (`F1a` 40.10 ms, `F1b` 27.95 ms, `F4a` 25.88 ms vs 80.21 ms control; 8.8–11.3 s offline; `#1038` 95.94 ms / 30.6 ms floor) | `docs/journal/2026-11-30-permutation-research-programme.md`; `frontier/atlas/README.md`; `frontier/atlas/catalog.json` | Verified pinned catalogue & historical witnesses |
| Constructor golf online progression (`v2` 522.77 ms → `v6` 313.41 ms vs 255.62 ms control; `v6` Rule 1 refutation; `v7` coarse-directory rejection) | `frontier/atlas/constructors/2026-11-30-band-bipartite-f1a.md`, `...-v6-sampled-cut-direct-elim.md`, `2026-12-01-band-bipartite-v7-coarse-directory.md`; `frontier/atlas/valuations/2026-12-01-multi-interval-and-v6.md` | Verified exact unpriced receipts & independent valuation audit |
| Ideal-parts interaction matrix (8W: `S` −3%, `C` −6%, `S+C` −36%, 195 → 125 ms) | `docs/journal/2026-11-26-rhizomatic-swarms-cross-reading.md` §1.3; `docs/site/blog/2026-11-26-complementary-bottlenecks.md` | Verified i9 factorial matrix |
| Sensate backpressure & three sensors (workstation #1093, release #1241/#1341 + v0.5.18 stall, editorial `EDITORIAL.md` / `editorial_pressure.py`) | `frontier/sensate-backpressure.md`; `frontier/claims/workstation-pressure.toml`; `frontier/claims/ship-completion-pressure.toml`; `frontier/EDITORIAL.md`; `frontier/tools/editorial_pressure.py` | Verified merged mechanisms & conceptual bounds |

### 3. Unresolved Source Leads & Editorial Questions for Owner Review

The following items from the dictated source material were either **omitted**, **softened to explicit recollection**, or **flagged for verification** so the draft never asserts an unsupported claim:

1. **French editions & printed pagination:** Deleuze & Guattari (*Mille plateaux*, 1980; Massumi trans., 1987, pp. 16–18, 21–22) and René Thom (*Stabilité structurelle et morphogenèse*, p. 319, quoted via Rosenstiehl & Petitot 1974, p. 50) were verified via `qu-reeds/asoc-autom`'s English PDF and translation records, not collated directly against the French printings. Check printed editions before formal quotation if publishing outside the project.
2. **London Underground graph attention neural network:** The architecture, dual-head structure, loss function, ETA metrics, and illustrative travel times (West Ham–Limehouse on c2c; Stratford International–King's Cross St Pancras ~7 min vs ~30+ min by Tube) remain the owner's recollections. Link the original repository or verify timetable figures if you want them stated as concrete data rather than illustrative memory.
3. **Omitted unverified external anecdotes:** Two recalled external examples from the transcripts were deliberately kept out of the essay body pending primary sources: (a) the provisionally dated May 2026 Hugging Face message-board incident ("phase one [big]") and "swarm hunters / colonised wikis"; and (b) personal speculation regarding Steve Yegge / Gas Town and "AI psychosis" (the essay retains the substantive critique of private, unintelligible naming conventions without naming or diagnosing any individual). Confirm whether you want either external incident researched and restored, or left out.
4. **Christmas 2025 harness inflection:** Presented explicitly as personal recollection rather than established industry chronology.
5. **Release `v0.5.23` superlative:** The transcript recalls the most recent release as "the largest performance improvement I've seen yet." The draft reports `v0.5.23`'s verified Wikidata scaling gains (11–13% at 8–10T, 8–10% at 12–16T) without asserting an unverified all-time record across every historical release.
6. **Exact JSON record & Antigravity slot-monopolisation incident:** The transcript recalls a specific JSON record initially limiting pulse to one-at-a-time and an episode where Antigravity appeared to monopolise slots before the 30 November 40-per-harness / 80-hold rule. The draft states the verified structural causes (the single-recruiter lock, global barrier predicate, and the 30 November 40-per-harness / 80-hold distinction in `swarm.toml` / `limits.toml`) without naming an unverified JSON filename or attributing a specific unverified monopolisation run.
7. **Missing external conversation excerpts:** Earlier Twitter posts preceding T1 (`PR #1994`) and the original ChatGPT thread behind the Bluesky excerpt (`PR #1993`) remain outside the repository.
8. **Part ordering & editorial choices for your review:**
   - Does the four-part order (**I. Dropping the Coordinator → II. Things Fall Apart → III. The Shape of the Work → IV. The Stigmergic Turn**) match the dramatic arc you want, or would you prefer **The Stigmergic Turn** immediately after **Things Fall Apart** (using the `v0.5.18` stall directly) and **The Shape of the Work** as Part IV?
   - Should the title keep **"Designing for absence"** or foreground **"If you love something, let it go"** or **"Where we're going, we won't need ship yapping"** (noting the house rule that titles should be intelligible cold to an outside reader)?
   - Which publication venue (`ocu.spin.systems`, `cog.spin.systems`, `mibz2`, or cross-post) do you eventually want to target?

### 4. Proposed Publication Figure Specifications (For Future Site Production)

If and when this draft is approved for publication, the five inline Mermaid/table figures above map to five bespoke SVG (and optionally interactive) figures following the visual-causal-reasoning style of `write-blog-post`:

- **Figure 1 (Part I — Coordinator Star vs Custodian + Shared Frontier):** Side-by-side architectural SVG. Left panel uses a muted amber hub (`Coordinator`) with downward bespoke-arrow stems to named role boxes (`Pathfinder`, `MONODROMY`, `Inboxes`) and upward escalation arrows to `Owner`. Right panel reproduces the 1 December Twitter schematic's crisp visual language: grey rounded `Custodian` box with identical `take one` lifecycle connectors to four green-outlined `Participant` boxes, each linked by double-headed green arrows to a shared `Frontier` tray (`Claims · Priorities · Leases · Evidence`), with an explicit visual annotation noting the absence of assignment arrows from Custodian to Frontier. *Caption boundary:* four participants are illustrative, not a launch ceiling.
- **Figure 2 (Part I — Disposable Participant Loop & Stigmergy Split):** Horizontal swim-lane or ring diagram splitting the shared environment into two horizontal bands—**Marker-based** (claims, priorities, flags, atomic Git CAS holds) and **Sematectonic** (commits, merged dependencies, evidence bundles)—with a single disposable participant traversing Sense → Select → CAS Acquire (showing a losing contender branching back to Sense) → Frozen Stop Test → Externalise → Integrate/Handoff → Clean Depart. *Caption boundary:* atomic CAS prevents conflicting holds through the protocol, not uncooperative pushes outside it.
- **Figure 3 (Part II — Narrowing the Pulse Barrier):** Two-panel causal diagram matching the 30 November diagnosis: Panel A shows Pulse A (`32/32 archived`, `i9 evidence returned`) stopped at a red repository-wide gate by unrelated Reswarm B (`40 started, 35 active`); Panel B separates local custody gates from shared resource gauges (live holds, pending arrivals, exact-pin queue), showing Pulse A opening Generation 5 cleanly alongside independent Swarm B. *Caption boundary:* shared native headroom and hold ceilings still constrain concurrent runs when genuinely contested.
- **Figure 4 (Part III — Effective Geometry, the Macarena Ledger & Constructor Golf Curve):** Two-part visual: (4a) Conceptual split showing a pinched London rail-time geometry beside the four decoupled Permutation Atlas obligations (`Product Discovery`, `Constructor Golf`, `Incubation`, `Valuation`) contrasted against a dead-ending arborescent decision tree; (4b) Clean horizontal dot/bar chart (with log or broken axis clearly labelled!) comparing `v2` (522.8 ms) → `v3` (431.6 ms) → `v4` (392.3 ms) → `v5` (378.7 ms) → `v6` (313.4 ms) online construction time against the shipped `ctrl_fwd` construction/total reference (`136.6 ms C / 255.6 ms C+E`) and annotating `v6`'s frozen Rule 1 refutation and the offline `F1a` witness (`8,772 ms` build, `40.1 ms` consumer) separately so distinct products are never conflated.
- **Figure 5 (Part IV — Three Orders of Intervention & Thom's Mosquito Cloud):** Left panel: three-tier staircase from Order 1 (instance fix) → Order 2 (standing instruction) → Order 3 (sensed feedback loop). Right panel: clean 2D visual of Thom's mosquito cloud showing an interior particle surrounded in all directions (free exploration) versus a boundary particle seeing all fellows in one shaded half-space (catastrophic inward turn), mapped visually to the three repository sensors (`Workstation`, `Release`, `Editorial`) with an explicit caption stating where the physical analogy stops holding (no literal sentience, no proved control-system stability, and pressure never overrides ownership or safety gates).
