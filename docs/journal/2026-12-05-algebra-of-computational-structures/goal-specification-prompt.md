# Toward a proper goal specification: the next Pro prompt

6 December 2026, 20:47. The owner asked what to pursue next after [the shortcut review](assembly-shortcut-review.md). Both that request and Claude's response, which includes the prompt for the same ChatGPT Pro chat, are preserved verbatim. The prompt asks for its result in goal-specification.md.

## Owner prompt (20:47)

ok now what do you think we should pursue next? you gave 3 points, but not a prompt. think about this deeply don’t just wing it, we want this done exceptionally well such that we get closer to the real goal. i see this as iterating closer towards being able to specify a goal properly

## Claude response

I went back over where we actually stand. I think the next prompt should step up a level, not refine the shortcut.

**What the destination's own definition says.** DECODER.md defines 10 GB/s for the whole decoder: 83.9 ms on Wikidata x4, against a reference of 174.9 ms. Two stations are both close to binding:
- the serial Huffman scanner, at about 140 ms;
- worker service divided by eight, at 146.9 ms.

Each needs roughly a 40% cut. Everything the mathematics has attacked since the derived BWT, Open's 13.53M visits, is one term inside worker service. So even a free traversal can't reach the target on its own. We've also been judging ideas by displaced visits, a unit the destination doesn't use.

The measured model matrix makes the same point. An ideal construction stage is worth more on its own than any other single stage. Ideal construction together with ideal scanning is worth far more than either alone.

**A correction to my last answer.** I suggested computing the two-byte pairs "during the run pass". I didn't check which station runs that pass. If it's the serial scanner, that would add load to the bottleneck that matters most. The prompt makes ChatGPT establish this before anything else.

**So the prompt asks for a goal specification, in five steps:**
1. The anatomy of the decoder, with every operation we've touched placed in its station.
2. The requirement for 83.9 ms under the measured coupling, including a direct answer on whether traversal alone can ever get there.
3. A per-operation price list for the i9, calibrated from existing receipts. It's tested by whether it retrodicts the results we already have: the wavefront STOP, the top-3-gram constructors, forward wiring, U10 and the lane occupancy.
4. A map of every mathematical lever onto that model.
5. The problem stated precisely, with Open, the derived BWT and the transfers as points in one family, the scanner included, and the subproblems it implies, ranked.

It goes to the same Pro chat, which already has the corpus and the checkers.

````text
This continues your assembly work. You have the reconstructed corpus and the checkers; keep using them.

We are trying to specify the goal properly. Everything so far has attacked one term: the traversal that Open's 13.53M visits represent. It has been judged by counting displaced visits. That may be the wrong level. The destination is defined for the whole decoder, and I want you to derive what the mathematics must achieve from that definition, not from the traversal alone.

THE DESTINATION AND THE MACHINE

The destination is defined in lmmx/mibz2 frontier/DECODER.md and frontier/CAPABILITIES.md: 10 GB/s of decoded output on the primary Wikidata workload on the i9-10900K, under the pinned measurement contract.

The latest reference cited in DECODER.md:
- v0.5.23 on Wikidata x4 (about 839 MB decoded), pinned 10 threads with 8 workers: 174.9 ms, 4.80 GB/s;
- scanner service about 140 ms, from a serial Huffman scanner;
- worker service divided by eight: 146.9 ms.

10 GB/s is about 83.9 ms, a log saving of about 0.73 from the reference. DECODER.md says that with unchanged stations the two terms would need roughly 40% and 43% reductions. It also says that changing the computation, its representation or its factorisation changes those demands.

The decoder is a coupled pipeline:
- a serial scanner S;
- an admission-controlled queue;
- parallel workers, each doing M + C + E + R;
- an in-order reader D.

The diagram and the hybrid model are in DECODER.md, and the measured-interaction protocol is in frontier/MODEL.md. The current model matrix (`python3 frontier/tools/frontier.py brief`, section "Decoder hybrid model", measured on the shipped parallel plan) gives:
- direct log savings for an ideal station: C 0.095, M 0.070, S 0.047, D 0.016;
- a joint C×S log saving of 0.452, with a strongly negative interaction.

Read first:
- DECODER.md in full, and MODEL.md;
- the receipts they cite: the zero-copy floor, the pooled scan, the warm paired oracle, the station-balance readbacks and the VM-to-i9 transfer ledger;
- docs/site/blog/2026-11-27-stages-built-to-fit-together.md;
- the Open code in src/open/: lanes.rs and its neighbours.

Then:

1. The anatomy. State exactly what each station computes and what it costs on the reference. Place every operation the mathematics has touched: Open's 13.53M visits; their construction (links, the kept set, inline words); run records; MTF; RLE1 and CRC; output movement. In particular:
   - In which station does the traversal live, and what share of worker service is it?
   - Which station produces the run records that your two-byte construction consumes?
   - If anything you have proposed would move work into the serial scanner, say so plainly.

2. The requirement. From the reference and the measured interactions, derive what must be true for 83.9 ms: which combinations of station reductions suffice, under stated assumptions about coupling. Answer directly: can any improvement confined to the traversal reach 10 GB/s? If not, what is the largest wall-time gain it could give even if it were free?

3. A price list that retrodicts.
   - Calibrate per-operation costs on the i9 from the existing receipts: a dependent load at the measured lane occupancy; a run record processed in a sequential sweep; a byte written; a Huffman symbol decoded; and whatever else the anatomy needs. Give the uncertainty.
   - Test the model by retrodiction. Within its stated error it must reproduce the outcomes we already have:
     - the derived wavefront STOP: 2.46–3.00× Open, construction and emission paid;
     - the top-3-gram online constructors: 2.99–3.15× Open;
     - the forward wiring: 2.7–3.0× faster than the XOR wiring;
     - the U10 instruction attribution;
     - the sampled-anchor lane occupancy.
   - Where it cannot, say which single measurement is missing, and how a workstation recipe would obtain it.

4. The map. Place every mathematical lever we have on this model:
   - the derived BWT;
   - Open's choice of kept set;
   - your two-byte transfers, both as a standalone directory and carried in Open's own per-row record;
   - the assembly certificates;
   - the Φ-phrase identity;
   - choice points.

   For each, give the station and term it can move, its ceiling if acquisition were free, and its acquisition price from (3). Say which stations the mathematics can plausibly move and which it cannot touch.

5. The goal, specified. Write the problem the programme should actually solve as a precise statement:
   - the information each station receives;
   - the class of permitted computations;
   - the calibrated cost functional;
   - the target.

   Where it is true, Open, the derived BWT and your transfers should appear as feasible points of one family. The scanner should appear in it too. Then derive the subproblems this statement implies, ranked by ceiling and by how plausibly mathematics rather than tuning can reach them. Name the first one worth a frozen workstation registration, if any is.

Treat this as a floor, not a fence. If the anatomy shows that the real mathematical opportunity is somewhere none of us has been looking, follow it as far as it goes and make it the main event. It might be in the scanner's Huffman and MTF stream, in construction, in how blocks are parallelised, or in the coupling itself. The standard of proof and the honesty of the accounting are the only things that do not bend: no credit for structure a station would have to discover by doing the work it replaces, and no wall-time claim the model has not earned.

Record the work in lmmx/mibz2 as docs/journal/2026-12-05-algebra-of-computational-structures/goal-specification.md, with any checkers beside it.
````

Why it's shaped this way:
- **Retrodiction tests the price list.** A cost model that would have predicted the wavefront and top-3-gram STOPs before they were built lets us stop learning from hardware failures. One that can't reproduce them tells us which single measurement is missing.
- **It may move the mathematics elsewhere.** The anatomy might show that the scanner or construction is where mathematics could matter: the Huffman and MTF stream, or how blocks are parallelised. If so, the prompt licenses it to go there. That's the point of specifying the goal before choosing the next object.
- **It carries your standing preferences:** no length limits, no output instructions, and the questions as a floor, not a fence.

I've committed this response and your request to the journal as `goal-specification-prompt.md`.
