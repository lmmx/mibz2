# The project's own methods, mined for the goal specification

6 December 2026, 21:10. The owner asked for the project's conceptual machinery to be mined and
put to use: the ideal-parts matrix, the hybrid system and the rest, including the rhizomatic and
stigmergic principles, wherever they help, without needing to name them. These are the methods
the journals record, each with its source and with what it does for the current question: what
would have to change across the whole decoder to reach 10 GB/s
([the goal-specification prompt](goal-specification-prompt-final.md)).

The list is a toolkit, not a procedure. Several entries settle points that were argued afresh
on 6 December, and those are marked.

## Principles for finding something

1. **Contraction along composition.** Find what moves together, compose it once, and recurse on
   the rest. Overload the notion on purpose: contract along the text as well as along the rows,
   allow agreement up to relabelling, and look for recurrences among the induction's own steps.
   Another phrasing: look for transformations that are secretly the same computation in
   different coordinates. Source: [essence.md](../2026-11-24-algorithm-level/essence.md). *Use
   now:* the residual's one-row bands have nothing to share in row order. The overloaded senses,
   text order above all, are the places to look.
2. **Enrichment along composition.** Let an existing step carry extra information under a richer
   algebra, as automatic differentiation carries derivatives with values, so that a later stage
   becomes cheap or unnecessary. The rider must be cheap to acquire and must not just restate the
   inversion. Source: essence.md. *Use now:* the scanner, MTF and run front all touch every
   symbol. What could ride along with them?
3. **The third question.** "Which later operation is necessary only because an earlier stage
   failed to retain, or cannot cheaply exploit, information it already encountered?" Source:
   essence.md. *Use now:* this is the natural mathematical form of the goal specification. Ask it
   at every station boundary, from Huffman to MTF to runs to construction to emission to RLE1.
4. **Closure.** After composition, the result must still be cheap to use: the access
   description, the successor lookup and the word payload must all survive. Otherwise the work
   has only been deferred. Source: essence.md. *Use now:* it explains why grammar expansion and
   the two-byte directory lost.
5. **Toy, missing ingredient, native surrogate.**
   1. Prove the result in a toy setting where it is known.
   2. Name the ingredient the hard setting lacks.
   3. Find a native surrogate for it, and size the surrogate from what it must mimic.

   Here the toy is perfectly clustering words, where the BWT has one run per letter, the codings
   of symmetric interval exchanges (Ferenczi and Zamboni). There decoding is arithmetic. Source:
   [toy-transfer](../2026-11-20-toy-transfer.md). *Use now:* name exactly what the once-used
   residual lacks relative to the toy, and ask what a native surrogate would be.
6. **The productive middle, not the average.** Direction comes from tension between programmes'
   results, not from averaging them. Transport compressibility came from a conflict between
   constructor golf, product discovery and decoder composition. Sources:
   [intensification](../2026-12-02-intensification-and-intellectual-effervescence.md),
   [rhizome: transversal research](../2026-12-02-rhizome-transversal-research.md). *Use now:*
   list the contradictions between results first. Example: the induction lost on narrow runs, yet
   the two-byte step found 42% of the residual composable.
7. **Run lines, never plot a point.** Grow offshoots from what is already moving, and keep the
   framework more provisional than the inquiry. Source: the same rhizome notes. *Use now:* the
   specification should state its own revision conditions, not fix a destination.
8. **Condensation.** An encoding is good when it makes the relevant information locally
   accessible (Demski; Eisenstat). Source:
   [condensation and operative knowledge](../2026-12-02-condensation-and-operative-knowledge.md).
   *Use now:* this is the right test for any new coordinate system for the residual.
9. **Adaptive factorisation.** The decoder can be a repertoire of exact operations assembled
   differently per block, according to its structure and the machine's state. That is more than
   dispatch: the computation's constitution varies. Source:
   [the decoder as an adaptive computational assemblage](../2026-12-02-adaptive-computational-assemblage.md).
   *Use now:* the family of feasible decoders in the goal specification should be indexed by
   block. Open, Cells and the derived BWT may each be optimal somewhere.

## Instruments for judging it

10. **The cost rules are the referee, not the generator.** Apply them after a candidate exists;
    never let them set the order of work. Source: essence.md. *Use now:* the price list in the
    goal specification judges; it must not choose what to look for. This is the guard against
    over-correcting into engineering.
11. **Producer plus consumer cost.** A proposal targets the minimum complete cost: producing,
    representing, consuming and retiring the information. Each proposal carries a consumer-cost
    certificate:
    - **removed:** which operations disappear;
    - **moved:** which operations move, and where to;
    - **consumer:** what new branches, boundaries and chains the consumer gains.

    Moved work is never counted as removed. Source:
    [producer-consumer cost](../2026-11-20-producer-consumer-cost.md). *Settles 6 December's
    work-versus-depth debate:* NSPC (#652) cut dependent walk steps by 3.5–7×, but building its
    jump table cost about one Open, and it ran at 1.82–2.38× Open.
12. **Ideal parts and supplied-part oracles.** Supply one part for free, measure the whole, and
    read off what a perfect shortcut would buy, directly and jointly. Sources:
    [ideal parts](../2026-11-24-algorithm-level/ideal-parts/), frontier/MODEL.md, and the four-arm
    oracle in the [24 November report](../2026-11-24-algorithm-level/reports/2026-11-24-from-search-to-formulated-problem.md).
13. **The hybrid system and operational laws.** The decoder is a closed network: a fixed
    population of blocks in flight, with the utilisation law, the forced-flow law, Little's law,
    asymptotic bounds and modification analysis. These hold without distributional assumptions
    and are operationally testable. Factorial and fractional-factorial designs measure
    interactions. Sources: [performance courses](../2026-11-24-algorithm-level/methodology/performance-courses.md),
    frontier/DECODER.md. *Use now:* the requirement step in the goal specification is an
    operational-laws calculation.
14. **Information complexity is not computational complexity.** The Hutter Prize is mibz2's
    mirror image. Work on the Pareto frontier of size, decode time and memory. STARLIT's
    reordering of articles is a precedent for changing coordinates before compressing. Source:
    [working backwards](../2026-11-20-working-backwards.md).
15. **Load-bearing, not decorative.** Classify every tool a result uses as load-bearing, analogy,
    relabel or decorative. In cycles 46–47, 8.8% of the tools were load-bearing pre-1950 ones,
    against a tagged 64.7%. Source: [classical tools audit](../2026-11-22-classical-tools-audit.md).
    *Use now:* classify every lever in the goal specification's map this way.
16. **Frozen screens.** State the rule before the data, and screen by counts before any timing.
    Source: [feathered screen](../monodromy/2026-11-14-feathered-screen.md).
17. **Confirmed, corrected, unsupported.** Check every outside claim against the archive and mark
    it. Source: [left-field archive check](../2026-11-07-left-field-archive-check.md).
18. **Hold out, then predict.** A cost model that retrodicts everything has fitted it: the 13/13
    retrodiction was a fit. Freeze the model, then test it blind on a variant it has not seen.
    Source: [carbon-depth audit](../2026-11-20-carbon-depth-audit.md).
19. **Rescue, not abandonment.** A failed implementation is feedback. Price its costly stage, seek
    independent constructive insight, and rerun distinct improvements under the same frozen gate.
    Source: frontier/README.md.
20. **Prior attempts.** Search for the operation, not the name. Cite what was found, and say
    either "new" or "revisiting X because Y was missed". Earlier attempts are not banned, but
    novelty must not be feigned. Sources: essence.md (24 November), restated today in the
    programme claims.

## Prior attempts that bear directly on 6 December's work

- **Multi-step transfers from interval intersections**, with emitted bytes and translation agreeing
  along a path. Astra C, 18 November:
  [astra-c-output-first](../2026-11-18-astra-c-output-first.md). This is the two-byte transfer's
  operation, with output reuse at later visits, priced in cache-line transfers.
- **Collective evaluation of dependent boundaries.** Astra B, 18 November:
  [astra-b-collective](../2026-11-18-astra-b-collective.md). Exact on identifiable regions; no net
  reduction on Wikidata.
- **Locating whole families of words by backward search instead of following paths.** Transport
  compressibility, 2 December: [transport-compressibility](../2026-12-02-transport-compressibility.md).
- **The cone structure of the block as a branched cover of the torus.** Origami lift, 20 November:
  [origami-lift](../2026-11-20-origami-lift.md). It is O(r) from the entry state, but it ignores
  run lengths, so it cannot determine the text.
- **Jump tables against the walk (pointer jumping in spirit).** NSPC (#652), in producer-consumer
  cost above.

## The loop that worked on 6 December (owner, 21:54)

> find the angle, chisel the crack, swarm the seam, mine autonomously stigmergically until a
> grothendieckian step change appears

How each stage ran that evening:

1. **Find the angle.** A fresh Pro chat was given the conditions for forming a question, not a
   list of questions ([encounter-prompt.md](encounter-prompt.md)). It came back with
   [the interval theorem](interval-return-words-and-occurrence-queues.md): any contiguous row
   interval induces an ordinary BWT under uv<vu, and the retained slice of the input supplies
   the interleaving.
2. **Chisel the crack.** The finding was put under adversarial reading:
   - an independent check;
   - its scope stated (contiguous intervals; an oracle result, not a bound);
   - kill tests and guards, including frozen selection rules, both counts reported and one
     baseline;
   - the prior-attempt search.

   Two overreaching conclusions were withdrawn
   ([correction](why-word-combinatorics-returned-to-rauzy-veech.md)).
3. **Swarm the seam.** Once the crack was a bounded, checkable question, it became a lead in the
   synthesis programme with its dependency explicit: the census chooses the cut, and the emitter
   test prices only that cut. One peer took it, not a wave.
4. **Mine stigmergically.** The leads, guards and corrections live in the programme claims and
   the journal, where the next participant meets them. In parallel, the unformulated question
   (GUIDs and the 25 ms gap) went back to Pro for the next angle.
5. **Until a step change appears.** The turn is a change of object, not a better constructor.
   Until one appears, the loop repeats.

The failure modes seen the same evening belong to the loop as well:
- re-deriving November's work under new names, guarded by the prior-attempt rule;
- hardening a class-limited result into a floor;
- launching peers on an arbitrary instance of the problem instead of the one a census would
  choose.
