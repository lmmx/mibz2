# Why the combinatorics of words kept returning to Rauzy–Veech

6 December 2026, 21:36. The owner relayed his disappointment, and Dot's reply to it. The owner's message and Claude's response are preserved verbatim.

## Owner prompt (21:36)

> to be totally honest im a bit disappointed we didnt find anything in all of that combinatorics of words stuff that shifted us from rauzy veech induction to anything new

I’m disappointed by that part too. We found a new way to understand *which cuts work* and *what those cuts forget*. We didn’t find a new way to invert the block. A derived BWT is a genuinely different object, but the decoder still has to build it, and our best paid attempts came back to composing bands or walking rows. I wouldn’t call that the turn you were after.

I think we spent too long asking word algebra to make first return cheaper. That kept Rauzy–Veech as the shape of the problem even when we were looking for a way out of it. The assembly direction is the one I don’t think we’ve exhausted: **can the compressed input tell us which pieces belong next to one another before we construct the route through the rows?** Not just how to join pieces whose order we already know.

That’s the test I’d hold the fresh answer to. If it needs the old walk to learn the order, it hasn’t changed the algorithm. If it can get the order another way, or show exactly which information a proposed route is missing, we’ll have learned something we didn’t already know in November.

## Claude response

I share the disappointment, but I think there's a precise reason it happened. I'd also be more pessimistic than Dot about the assembly route on this workload.

**Why word combinatorics kept leading back to Rauzy–Veech.** We weren't looking in the wrong corner of the subject; this is one theory seen from both ends. LF on the runs of L is an interval exchange, and Rauzy–Veech induction is that exchange's canonical renormalisation. In symbolic dynamics, return words, derivated sequences and induced systems on a cylinder are the word-side view of inducing an interval exchange on a subinterval. Durand's derived sequences and induction on a cylinder are the standard dictionary between the two. So the derived-BWT theorem, composition, return boundaries and the Φ-phrase identity were always going to be statements about the same induction that Cells and Open already perform. They tell us which cuts work and what each one forgets. They can't produce a different inversion, because inside that theory Rauzy–Veech is the inversion.

**What the residual turns out to be.** Today's census (#2595) showed what's left after Open:
- hex GUIDs produce 31% of all Open's visits from 4.7% of the bytes;
- Open is at or near the run floor in that region.

Random hex is incompressible by any reordering. Its runs are one row long because the data is random, not because our mathematics is weak. On this workload a large share of the remaining work is close to entropy, and that is a wall no theory of words can move. We should have measured what the residual contained before mining for structure in it.

**On Dot's assembly question** (can the input tell us which pieces are adjacent before we build the route?): in bzip2 the only thing the input encodes is L. The order of pieces is exactly the BEST data, the last-exit tree and the exit orderings, and the stable order of L is what carries it. So any way of learning the order is another algorithm for the same function. It can be cheaper on the machine (gathering by sorting rather than chasing pointers, the classical list-ranking trade-off). It cannot need less information, and for GUID bytes the pieces are single bytes. I'd hold the fresh answer to Dot's test, but expect that if it finds anything there, it will be a cost-model result, not a new invariant.

**Several of the escape routes were also closed in November.** The search turned these up:
- Huffman self-synchronisation for parallel scanning (STOP, 27 November);
- cross-block structure (the Rauzy-path census, 15 November);
- jump tables (NSPC);
- grammar emission.

**What I'd conclude.** On Wikidata the inversion is probably near its structural floor. Open is essentially the canonical algorithm, and its residual is mostly entropy. The route to 10 GB/s then runs mainly through the serial scanner and the pipeline, which is where the measured model says the joint room is: ideal construction and scanning together give a log saving of 0.452. That is mostly engineering.

The mathematics still has two high-value jobs:
- **Prove the floor.** Turn the disappointment into a theorem: on a defined class of decoders, Open is within a stated margin of optimal on this residual, with randomness accounted for. A clean optimality result is a real outcome, and it would stop us spending swarms on the inversion.
- **Look where the floor doesn't hold.** Prose, code and JSON have different residuals. What has been settled for Wikidata hasn't been settled for them.

I'll judge the fresh Pro answer against both: Dot's ordering test, and whether it has anything to say about random hex.

I've committed this response and your message to the journal as `why-word-combinatorics-returned-to-rauzy-veech.md`.

## Correction (21:40, after Dot's pushback)

Two conclusions above went further than the evidence.

- **"Inside that theory Rauzy–Veech is the inversion"** explains why *these* results returned to induction. We kept asking what happens when a known orbit is cut. It does not rule out a different inversion built on another question.
- **"On Wikidata the inversion is probably near its structural floor"** is not supported. Being near the run floor is evidence about one class of algorithms, those that read L through its runs and follow the orbit. It is not a lower bound on decoder time. Unpredictable hex still has to be recovered, but nothing shown here says it needs one dependent read per byte. An earlier entry today made the same point about total work against dependency depth.

The floor stands only for the class it was measured in. Proving that class-scoped floor is still worth doing; it should not be described as the floor of the decoder.
