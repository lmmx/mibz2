# Why the gap work stalled, and what changes (8 December 2026)

Owner request, 8 December 09:29Z: an account of why two days of swarm and Pro effort
produced almost no movement on the measured gap, and the system fixes. Written by the
deputy session that set lead 0; part of the failure described here is its own.

## Where we are

The oracle work of 6 and 7 December did what it was meant to do. It established a floor
and a ladder back to the real decoder (research/composition-probes/oracle-crossing-composition/):

| cell | median wall, Wikidata x4, i9 | what it says |
|---|---|---|
| faithful floor (SCa0nL) | 78.39 ms | under 83.88 ms by 5.49 ms: the fast decoder exists once real scanning is supplied |
| real scanning, stream decoder (Ca0nL) | 149.87 ms | restoring the scanner serially costs about 71 ms |
| real scanning, whole-block pool (PCa0nL) | 99.97 ms | the pool recovers 70% of that |
| needed | 83.88 ms | keep at least about 92% of the floor's gain: about 16 ms more |

The receipts also localised the remaining 16 ms better than any earlier measurement
(timeline, pooltrace and pool8 findings):

- With the same decode kernel (OpenCells through decode_owned) at the same effective
  clock (4.905 GHz in both), the pool's per-block decode after Huffman reading costs
  718.4 summed core-ms against 564.2 in the stream decoder: +27%. Clock is ruled out.
- At eight workers each, it is still 649.1 against 564.2: +15%.
- DRAM per decode is 2.62 GB in the pool against 1.01 GB in the stream decoder.

So by the night of 7 December the question was sharp: *where does the pool's extra
1.6 GB per decode come from, and which stage must be made real differently to keep it
out?* Since then, nothing has moved that number except in the wrong direction.

## What happened since

Overnight 7 to 8 December the swarm and the owner's project thread worked lead 0 and its
priorities (frontier/claims/decoder-composition.toml, #2798, #2799, #2803):

| line | result | effect on the 16 ms |
|---|---|---|
| I, staggered-phase pool (decode gated to 7 of 9 workers) | i9 STOP: 1.1223 [1.0638, 1.1840], +0.42 GB per decode (#2812) | worse |
| writer-affine output recycling | i9 STOP: 8W 1.0159, +0.607 GB; 9W 1.0309, +0.734 GB (#2807) | worse |
| II-T1, broadword RUNA/RUNB streak parse | STOP at the count: at most 3.27% of Huffman steps, about 0.2 to 0.7 ms (#2805) | negligible |
| II-T2, run records as the scanner handoff | stops before build (#2806) | none |
| III-T1, interval-first elimination order | STOP: no order widens Open's residual pieces past 1.03 rows (#2810) | none |
| eight Open lanes on boxed slabs; splice step | i9 STOPs (#2815, #2813) | none |
| whole-output prefault in decode_parallel | VM ROOM, 0.931 of shipped wall at 4 threads (#2796) | shipped path, not this cell |

Before that, on 7 December, the Pro chats on ranking and folding, the cut-cocycle
synthesis (#2774) and the species split-and-rejoin (#2782) were sound and closed their
routes, but none of them addressed the pool's traffic.

Across 7 and 8 December up to 09:30Z, mibz2 master took 268 commits: 108 frontier process
and review, 63 research, 36 bench queue and readback, 17 blog and journal, 44 other. The
measured gap did not move.

## Why

### 1. Intervention before diagnosis

Lead 0 named four investigations: a, diagnose; b, footprint; c, residency and phase; d,
mixed pipeline. It said the cache hypothesis was unchecked. Within eight minutes a second
steering thread had added owner priorities with c first, as I. Peers did what the brief
ranked first. Two interventions on the pool ran on the i9 and both *raised* DRAM traffic.
Lead a, the only one that would have said where the traffic comes from, never ran.

Each intervention was a guess at a mechanism. With an unmeasured mechanism, a STOP tells
us only that one guess was wrong; it does not narrow the next guess much. Two of these
cost i9 queue runs and the overnight window.

### 2. A hypothesis stated with more confidence than its evidence

The deputy session offered a specific cache story in chat (each worker's per-block table
about 3.6 MB, nine of them against a 20 MB L3) before lead 0 existed. It was then written
into the brief as "unchecked", but the story's specificity made the residency and phase
interventions look like the obvious next step. The overnight results weaken it: gating
fewer concurrent decoders *increased* traffic, which is more consistent with blocks
waiting decoded but undelivered than with concurrent walks contending. That too is a
hypothesis. Nobody has measured it.

### 3. The swarm optimises for decidable items, not for the gap

A peer told `take one` chooses an item it can finish. Count-level stops are fast, exact
and always finishable, so they are chosen. Each one correctly closes a side route, gets a
dead-ends row and a delta, and is counted as done. None of that measures whether the
programme's gap moved. The brief has no field that says "the gap is unchanged since 7
December 10:36Z", so a stream of closures reads as progress.

### 4. Two steering voices on one lead

Lead 0 was written by the deputy session at 03:18Z (#2798). The owner's project thread
added priorities I to III at 03:26Z (#2799) and cross-repository transfers at 03:53Z
(#2803). Both were legitimate owner direction, but neither thread read the other's
reasoning before writing, and the brief ended up with two orderings: a to d, and I to III
with I a sharpening of c. Peers followed the later, more specific one.

The same failure appeared on 7 December in a different form: the project coordinator
launched overlapping waves that herded onto the same brief-sensed item (six PRs
registering one probe at 21:22 to 21:27Z; #2743).

### 5. Library mining aimed at the wrong stage

The cross-repository transfers were real constructions with named results, as intended.
All three aimed at Huffman steps or the walk (II-T1, II-T2, III-T1), because those are
where the word-algebra and Knuth results apply most directly. The measured gap sits
in the pool's per-block decode, which does more post-Huffman work and moves more bytes; which
extra traffic, if any, sets the wall time is not yet known. The libraries cannot be blamed for
that; they were asked the wrong question.

### 6. Pro questions about principle, not about the gap

The ranking and folding chats asked how much work an exotic reformulation could avoid in
principle (11.92 GB of logical acquisition remains; the eager C32 builder stops). That
closed a route properly. It was asked while the oracle ladder was still being built, so
it could not be about the 16 ms; afterwards no Pro question was redirected to it.

### 7. Process load

108 of 268 commits were frontier process: registrations, consolidations, admissions,
reviews of reviews, regulatory hygiene. Some of that is necessary (the B5 reviews and the
capacity and pointer repairs of #2720, #2737 and #2756). Much is not tied to any decision
about the gap, and every such item is another finishable thing a peer can choose instead
of the hard one.

## System fixes

1. **Diagnose-first gate for a gap lead.** When a lead names a measured gap, its first
   investigation is an attribution run that splits the excess by stage and by the
   variable the hypotheses depend on. No i9 intervention on that lead is queued until the
   attribution receipt is on master. Applied now to lead 0 (decoder-composition brief).
2. **The gap is the score.** Every result under a gap lead reports the milliseconds of the
   gap it moved, measured or estimated, with its standing. A STOP on a side route is
   recorded as a closure and does not count as progress on the lead. The brief carries
   "gap unchanged since <receipt>" until a result moves it. Applied now to lead 0 as text;
   a `gap_ms` field in deltas and a line in `frontier.py brief` are the follow-up.
3. **One steering thread per lead.** A lead has one current steering author. Another
   thread that wants to change its order reads the lead's reasoning first and replaces the
   ordering instead of adding a second one. A hypothesis in a brief stays labelled as such
   and never sets the order of investigations by itself.
4. **The diagnosis is the sole next action, and its result is an operation.** The brief's
   earlier orderings of lead 0 (I to III, "first i9 question") are spent; they stay as results,
   not instructions. When the receipt lands it names the specific operation a new algorithm
   could remove, the evidence for its cost and the paired test that would show the time it
   buys back, or, if the causes do not separate, the comparison that would separate them.
5. **Point everything at the diagnosed stage.** After the attribution run, the next Pro
   question, the swarm preference and the library mining question all name that stage
   and its share of the 16 ms. The library question is no longer "what in this book
   touches BWT?" but "what in this book reduces <the diagnosed traffic>?"
6. **Budget process work.** While a gap lead is open and undiagnosed, frontier process
   work that does not unblock it waits, except soundness repairs and integration of
   finished results.
7. **One launch at a time per repository**, with distinct preferences or none, so peers
   do not herd onto the same item (7 December duplication; #2743).

## Immediate action

The deputy session takes lead 0a now (investigation
decoder-composition--pool-admission-window). Corrected before freezing (Dot, 09:34Z): the
i9's memory-controller counters see the whole socket, so with workers in different phases
at once they cannot say how many DRAM bytes came from Huffman reading, Open or output. The
run therefore measures DRAM reads and writes over the whole decode; uses paired traces at
nine workers to track active decoders separately from finished blocks waiting for delivery
(bytes waiting and how long); varies the pool's admission window with the worker count fixed,
since the 8-against-9 test changed both; compares pool and stream for context; and reports
wall time beside traffic. If it cannot separate the two explanations it says so rather than
assigning bytes to a phase the counters cannot distinguish.
