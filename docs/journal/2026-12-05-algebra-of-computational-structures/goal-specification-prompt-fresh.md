# The goal-specification prompt, for a fresh chat

6 December 2026, 20:54. This revises [the goal-specification prompt](goal-specification-prompt.md) for a fresh ChatGPT Pro chat, following Dot's comment. The owner's message, which relays Dot, and Claude's response are preserved verbatim.

## Owner prompt (20:54)

er, i am not “going back to an assembly chat”, not sure what you mean. i do not talk to swarms they. are fire and forget type operations

ok dot says:

The newest entry I can see is [the goal-specification prompt](https://github.com/lmmx/mibz2/commit/0f8e725a). It’s addressed to the existing assembly chat, so I don’t think I’m seeing the fresh chat’s answer yet.

What I like about the reset in that entry: it stops treating “skip more Open visits” as the goal. The two-byte shortcut skipped 5.1M visits on paper, but the standalone version needed 6.4M descriptors, and it doesn’t touch the serial Huffman scanner. The new question is better: **what would have to change across the whole decoder to reach 10 GB/s?** I’d give a fresh Pro chat that target and the failed experiments as evidence, without making it inherit the old chat’s preferred answer.

## Claude response

Sorry, my wording confused things. By "the assembly chat" I meant the ChatGPT Pro conversation that wrote `assembly.md`, not a swarm. But Dot's point stands either way. The goal prompt opened with "This continues your assembly work", which is wrong for a fresh chat. It would also have made the new chat inherit the old one's framing: transfers, displaced visits, "your" constructions.

I've rewritten it for a fresh Pro chat:
- **It grounds itself.** It reads the sources at a pinned commit and cites them, and the source wins over my description.
- **The past work is evidence, not a direction.** The residual figures, the wavefront and top-3-gram STOPs, what the assembly investigation found, the withdrawn ideas and the four-lane walk are all presented as evidence of what does and doesn't pay. Nothing is phrased as the answer to build on.
- **It can measure for itself.** It's pointed at the assembly checkers' preparation script, which rebuilds and verifies all 431 corpus blocks.
- **The five steps are unchanged:** anatomy, requirement, a price list that retrodicts, the map, and the goal specified. So are your standing preferences.

````text
You are starting with no context. Spend the first part of this work reading the sources themselves, in the public GitHub repository lmmx/mibz2. Record the commit SHA of master when you start, and cite every statement by path and SHA. Where my description below disagrees with a source, the source wins; say so.

The question is what would have to change across the whole decoder to reach its destination. I want that derived from the destination's definition and the measured machine. Do not derive it from any one line of research that came before.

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

THE EVIDENCE SO FAR (evidence, not a preferred direction)

Recent research has concentrated on one term: the traversal of the shipped "Open" decoder, which keeps a set of rows and decodes by first return (docs/site/blog/2026-11-18-cutting-the-loop-open.md). Read the following as evidence of what does and does not pay, and why:

- **Where Open's work lies.** On 116 held-out Wikidata blocks (104.4 MB), Open takes 13.53M edges. 62.7% of them fall in the 17% of bytes used once, at 2.09 bytes per visit, against 17.20 elsewhere (research/composition-probes/open-selective-contraction/RESULTS.md).
- **Derived-column construction.** Its i9 receipt is a valid STOP at 2.46–3.00× Open, construction and emission paid (research/permutation-constructor-probes/derived-column-wavefront-constructor/ and frontier/atlas/constructors/2026-12-06-derived-column-wavefront-constructor.md). The top-3-gram online constructors ended at 2.99–3.15× Open (frontier/atlas/constructors/2026-12-01-top3gram-flat-c32-online-baseline.md).
- **The assembly investigation.** docs/journal/2026-12-05-algebra-of-computational-structures/assembly.md, with its checkers in assembly-checks/. Their preparation script reconstructs and verifies all 431 corpus blocks from the bench data, so you can measure for yourself. That investigation:
  - found that Open's residual visits are not the context graph's choice points;
  - built exact two-byte transfers from the BWT runs alone. These displace 5.12M visits on paper but need 6.44M descriptors, and 75% of the once-used saving sits in descriptors covering a single row.
- **Context clocks, numeric rank charts and sparse synchronisation certificates** are recorded obstructions or withdrawn (the "Settled" list in derived-bwt-campaign-opportunities.md, and residual-first-reply.md).
- **The four-lane walk.** It already takes free starting rows and keeps output in pieces (docs/site/blog/2026-11-27-stages-built-to-fit-together.md).

Then:

1. The anatomy. State exactly what each station computes and what it costs on the reference. Place every operation the mathematics has touched: Open's 13.53M visits; their construction (links, the kept set, inline words); run records; MTF; RLE1 and CRC; output movement. In particular:
   - In which station does the traversal live, and what share of worker service is it?
   - Which station produces the run records that the two-byte construction consumes?
   - If any proposal in the evidence would move work into the serial scanner, say so plainly.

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
   - the two-byte transfers, both as a standalone directory and carried in Open's own per-row record;
   - the assembly certificates;
   - the Φ-phrase identity;
   - choice points.

   For each, give the station and term it can move, its ceiling if acquisition were free, and its acquisition price from (3). Say which stations the mathematics can plausibly move and which it cannot touch.

5. The goal, specified. Write the problem the programme should actually solve as a precise statement:
   - the information each station receives;
   - the class of permitted computations;
   - the calibrated cost functional;
   - the target.

   Where it is true, Open, the derived BWT and the transfers should appear as feasible points of one family. The scanner should appear in it too. Then derive the subproblems this statement implies, ranked by ceiling and by how plausibly mathematics rather than tuning can reach them. Name the first one worth a frozen workstation registration, if any is.

Treat this as a floor, not a fence. If the anatomy shows that the real mathematical opportunity is somewhere none of us has been looking, follow it as far as it goes and make it the main event. It might be in the scanner's Huffman and MTF stream, in construction, in how blocks are parallelised, or in the coupling itself. The standard of proof and the honesty of the accounting are the only things that do not bend: no credit for structure a station would have to discover by doing the work it replaces, and no wall-time claim the model has not earned.

Record the work in lmmx/mibz2 as docs/journal/2026-12-05-algebra-of-computational-structures/goal-specification.md, with any checkers beside it.
````

I've committed this response and your message to the journal as `goal-specification-prompt-fresh.md`. The earlier version stays as the record of what was first proposed.
