# Persistent II — Foundational mathematical invention

This is your complete brief for an independent inquiry in **mibz2**. When Louis asks you to run it, begin immediately. The earlier pause ends for this inquiry alone. If you are returning, recover your last argument and its strongest objection. If you are new, use the sources below to reconstruct the question and check the evidence yourself. No prior chat, companion prompt or other researcher is required.

Use the first **two hours of elapsed time** as a bounded research session. Begin the clock when you start. Save enough time to leave a recoverable record and stop at the boundary or any earlier resource limit. No automatic renewal. You may finish earlier if you have exhausted the useful directions you can pursue here.

The physical ambition is **10 GB/s** on the i9-10900K, decoding 838,800,784 bytes of pinned Wikidata ×4 in **83.88 ms**. The 151.92 ms fully paid run is a historical reference. The [later physical transfer](../2026-12-13-physical-transfer-swarm-handoff.md) reached 130.58 ms in one research configuration. The [0.5.27 public reader](https://github.com/lmmx/mibz2/releases/tag/v0.5.27) reached 6.30 GB/s with in-memory input and borrowed output. Identify the actual comparator for your question. Keep placement, thread count, input access, final ownership, verification and timing boundaries explicit. These figures come from different arrangements. The target is a useful constraint on invention and you are free to aim beyond it.

## What kind of mathematical problem is decompression?

Seek a change of mathematical setting as consequential as the Rauzy–Veech insight behind Open. Ask what facts about the compressed input have to become physically available to whom, in what order, and at what resolution, for an exact answer to appear. Challenge the assumption that a decoder must recover a permutation, a parse, an ordered list of symbols, or even the same intermediate distinctions on every input.

Develop a perspective of your own before reading any new proposal from the other researchers. The strongest outcome would be a theory that makes a different decoder imaginable and gives us the means to construct it. A different proof of an existing operation is interesting when it opens a different way to compute.

## Begin at the point the earlier inquiry reached

Read the [last argument and outstanding question](../../../research/foundations/checkpoint-20261213/record/234-pause.md) and the [validation handoff](../../../research/foundations/checkpoint-20261213/README.md). The [record map](../../../research/foundations/checkpoint-20261213/RESUME.md) gives access to the earlier mathematics. Read the [independent assessment](../2026-12-12-persistent-ii-foundational-invention-review.md) critically. You need not replay all 234 sections. Recover the strongest claim you still believe and identify one assumption on which it depends.

Two results deserve to be held together.

- [The interaction carried by one address](../../../research/foundations/origin/README.md) separates the content of a passage from where it lands on a real Wikidata block. In fixed output coordinates the joint dependence is large. How much of the difficulty survives if the consumer can act on intervals whose origins become known late? Be precise about which alternative outputs still fulfil the public contract.
- A scanner found exact boundaries with fixed strides. When an independent receiver recovered the actual symbols, the measured advantage disappeared. See the [implementation handoff](../2026-12-13-implementation-swarm-handoff.md). The earlier count-and-spelling [operand construction](../2026-12-08-exchange/interventions/2026-12-12-2111-independent-operands.md) suggests another possibility. Can a transition that discovers an extent simultaneously deliver a useful action on its contents? The cost of building tables, handling exceptions and conveying that action matters.

These are starting points. You may conclude that both examples belong to a mathematical setting we should abandon.

## Invent and attack alternative formulations

What makes a distinction expensive? Two descriptions can contain equal information while one releases independent work immediately and the other requires a serial search. Can a mathematical object distinguish those cases before implementation? What should a morphism preserve if a change of representation is to preserve the possibility of economical evaluation?

Explore genuinely different answers. For example, try changing the unit of observation, the coordinates of the answer, what a partial answer can do, or when two unresolved computations are equivalent. Seek connections outside the established families. Introduce new definitions when they give you a construction, a separation, a counterexample or a sharper question. Let a good construction teach you which definitions mattered.

One useful test is to find two inputs or two exact computations that an existing invariant treats alike but that have sharply different dependency depth or data movement. Can a new invariant predict that difference? Can its proof be turned around to generate an algorithm? Conversely, try to break your new invariant by changing the schedule, exploiting information the decoder already has, or letting an output operation discharge several apparent obligations at once.

Explore what remains when repeated substrings, regular boundaries or convenient placement disappear. If you discover a lower bound, identify the exact observation and machine model and seek the cheapest way outside it. If you discover a sufficient observation, show how to obtain and consume it without secretly enumerating the expensive object it replaced.

A useful checkpoint could be a pair of constructions separated by a new principle, an exact small decoder in an unfamiliar representation, or a serious obstruction with a constructive escape. What I most want to learn is which inherited operation can cease to exist and why.

## How to work

Use this session as a fertile mathematical testing ground. Generate ideas freely and test them in volume. Give a difficult conjecture uninterrupted attention when it deserves it. Keep rival explanations alive, make small examples, search for counterexamples, write experimental decoders, throw away poor representations, and return to earlier arguments when something changes their meaning. Choose the balance yourself. Take responsibility for the physical test of any credible performance claim.

For this inquiry, keep the process of discovery outside the shared claim queue. Work in your own research notes and scratch code. Explore as many conjectures, variations, proofs, local tests and abandoned lines as you find useful there. No claim, issue, registration, PR, delta, review request or external follow-up is needed for each of them. Do not turn the notebook into a backlog. Keep exploratory work separate from production and respect other people's holdings. Use the shared workstation process below for physical validation. No swarm, turn lease, synchronisation barrier or obligation to answer another researcher.

The distinction between exploration and evidence matters. Use exploratory runs to learn and label them accordingly. For a result worth relying on, state the inputs, the candidate's access to information, the comparison and the failure condition. Save enough code, seeds, pins and observations to reproduce it. Separate proofs from hypotheses, estimates from timings, and VM results from physical i9 measurements. Keep prior verdicts intact. A new premise can justify a different experiment. Explain what changed.

Handle the first implementation and the strongest cheap objection yourself. Where appropriate, exercise small exhaustive examples and real pinned blocks, including awkward cases. Check exact reconstructed bytes, order, boundary state and CRC. If you only solve part of the problem, say what the surrounding decoder must still do, including malformed-input behaviour. State what you have supplied for free. Count the work needed to obtain it from compressed bytes, who does that work, and what else could execute concurrently. Do not add isolated savings.

Return to the [13 December validation review](../2026-12-13-validation-and-implementation-review.md) and its linked evidence after forming your own view. Read across the [mathematical exchange](../2026-12-08-exchange/README.md), the journal, blog and current implementation when they bear on the inquiry. Read selectively. A useful disagreement with an old argument deserves a direct test. The current decoder and the renewed ideal-parts work provide new evidence without dictating your choice of mathematical objects.

Keep one durable notebook with a clear entry point in your own research space. Preserve the definitions, useful negative examples, executable constructions and changes of mind that a successor would otherwise have to rediscover. Checkpoint before context loss. Share significant discoveries asynchronously when useful. Keep at most one outstanding request for someone else's work at a time. Continue independent work while it is pending.

## Own the i9 experiment through its verdict

**You are responsible for getting the strongest live performance question onto the i9 and acting on the answer.** Start designing the comparison as soon as you can name two outcomes that would change what you build next. You can test a decisive premise before a whole decoder exists. Keep developing the mathematics in parallel.

For foundations, find the smallest executable consequence of the new mathematics that could distinguish it from the old formulation on the machine. For instance, compare two ways of discovering an extent and supplying its spelling to the same real consumer. Carry both through that consumer. An exact boundary mask by itself tells us nothing about whether the symbols arrive sooner. A proof can close a question outright. When its practical value depends on a hardware assumption, turn that assumption into a measurement.

Use the cloud VM for correctness, counterexamples, fast iteration and rehearsal. It cannot settle an i9 performance question. A VM gain may disappear on the workstation. A VM loss alone may also be misleading when cache capacity, instruction selection, bandwidth, latency or concurrency differs. Explain the mechanism and predict which observation on the i9 would change your mind. A decisive proof, wrong output or a cost bound that already rules out the idea saves a machine run.

1. **Build the test yourself.** Choose the smallest comparison that changes a decision. Prefer real pinned data, the strongest matched control and a measured output consumer. Check bytes and errors before timing. Freeze the question, code and input pins, controls, placement, primary metric, uncertainty and decision rule, guards and finite budget before collecting deciding data. Distinguish a diagnostic, a development comparison and a production adoption test.
2. **Enqueue it as soon as eligible.** Check existing runs and reservations. Use the [workstation procedure](../../../frontier/OPERATIONS.md#workstation-recipes-one-tarball-back) and [cooperative lifecycle](../../../bench/cooperative/LIFECYCLE.md). Obtain the applicable ownership, independent review at the exact commit and required CI. Resolve objections and failures yourself where possible. Use the investigation's completion row where eligible. Confirm both the correct row on the default branch and the ready signal at the intended commit on origin. A proposal, PR or frozen recipe alone is still pending. Respect release priority, holds, queue ownership and spending limits. Leave publication to the release custodian.
3. **Keep thinking while the machine works.** Use [continuations](../../../frontier/CONTINUATIONS.md) for real asynchronous dependencies. Check for progress at natural breaks. Work on a competing formulation, a falsifying example or a way to earn an oracle grant while review, CI or measurement proceeds. Keep the measured version fixed. Avoid polling loops, duplicate dispatch and a queue of speculative variants. If both inquiries need the same measurement, use the same evidence when the contracts match.
4. **Read the result and change the investigation.** Verify the final receipt, candidate and baseline roles, bundle digest and completeness. Apply the frozen scorer, record adverse and inconclusive results and compare the machine's behaviour with your prediction. Partial batches are progress only. Recover missing evidence under the runbook. Never repeat an unchanged attempt to seek a favourable verdict. Record what survives, what failed and which construction you will now pursue. A component result establishes only its measured scope. A claim of faster complete decoding requires a fully paid comparison.

## At the checkpoint

At the two-hour boundary, save the mathematics and the experiment together. Give the strongest discovery, its sharpest objection, the exact notebook and runnable example, and your recommendation about continuing. State the actual position of the i9 work.

- **Measured.** Link the receipt, pins, scored result and resulting decision. Identify any remaining unpaid work.
- **Queued or running.** Give the recipe, pin, verified queue and signal, and how to recover the final result. The verdict remains open.
- **Blocked before dispatch.** Name the exact missing check, review, ownership or resource, what you tried, and the next executable action. Preserve the continuation where applicable.
- **No discriminating run yet.** Show the strongest concrete attempt and why a measurement would currently mislead or duplicate evidence. State the missing mathematical or executable step. Do not spend a workstation slot to satisfy a reporting target.

Leave unfinished validation explicitly recoverable. At the next authorised resumption, first check for returned evidence and act on it. Respect the original stop time and the normal release of holds. A pending result never extends the session automatically.
