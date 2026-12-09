# Walk-free decoding, and the prior formulation

6 December 2026, 21:00. The owner relayed Dot's reading of the question behind the Rauzy–Veech exchange. The owner's message and Claude's response, which includes a further addition to [the fresh goal-specification prompt](goal-specification-prompt-fresh.md), are preserved verbatim.

## Owner prompt (21:00)

I then added “do you see where im going with my question” and dot replied

I think so. You’re not asking **how to make the walk faster**. You’re asking whether **the walk has to be part of the decoder at all**.

What if the decoder never builds a map and then chases it row by row? What if it takes the bands it gets from the compressed stream, composes them as bands, and builds **both the destination and the ordered bytes** together? You still have to write every output byte, but writing a known stretch is different from following a chain of dependent reads to discover it.

That would change what the pipeline computes, not just speed up one of its stations. Rauzy–Veech is evidence that this kind of change is possible for the routing. The question you’re pointing at, I think, is whether the **byte-producing construction** can stay compact under those same updates.

## Claude response

Dot has read it right. And it's the same question the project formalised on 24 November, which matters a great deal for the prompt you're about to send.

**The walk-free decoder has been built, and it shipped.** That was Cells, the Rauzy–Veech induction. It composes bands and ends with one interval holding the text's word, without following a point. It replaced the walk-based kernel of the time. Then Open kept the narrow runs and composed only the wide strips. On the frozen test block, 68.6% of runs are a single row long, though they hold only 3.9% of the rows. So the shipped decoder is already the hybrid Dot is describing: it composes bands where they are wide and walks where they are one row wide.

**That is why the residual resists composition.** A band one row wide doesn't compose into anything: composing it is the walk. Today's numbers say the same thing in three ways:
- the two-byte transfers needed 6.44M descriptors, and 84.6% of them cover a single row;
- the induction's 1.81 r rules come to about 13.6M on the held-out blocks (taking the 7.51M runs the assembly join consumed), against Open's 13.53M edges;
- the 24 November report's breakthrough bar, fewer than one read per lone row, was not met by any of twelve senses of "moving together" once every charge was counted.

**So the precise form of your question** isn't whether the walk has to exist. It is whether there is a coordinate system in which the residual has wide bands. In BWT row coordinates a once-used string is scattered; in text coordinates it is contiguous. The walk is the gather between the two. The classical alternative to gathering by chasing is gathering by sorting: external-memory list ranking costs about a sort's worth of block transfers, not one random read per element. The project priced a version of this (Chiang-style list ranking) in the 20 November audit. Whether that price holds, against an L3-resident block and the four-lane walk, is a question the goal-specification work should settle, not assume.

**The bigger point is memory.** The fresh chat's step 3, a price list that retrodicts and holds out evidence, was already attempted on 20 November. That model retrodicted 13 of 13 results, and the audit then showed this was fitting, not prediction. The 24 November report already set a currency, a breakthrough bar and mathematical targets T1–T6. Without these, the fresh chat will redo them. Send this as the last addition (or as the next message, if the prompt has gone):

````text
One more addition to the evidence. The project formulated this question before, and your work must start from that formulation, not repeat it:

- docs/journal/2026-11-24-algorithm-level/reports/2026-11-24-from-search-to-formulated-problem.md (24 November). Its main points:
  - It set the currency: addressed reads Q, dependent depth D, passes P and state S, with acquisition included.
  - It defined a breakthrough as fewer than one read per lone row.
  - It built twelve senses of "moving together", and none met that bar once every charge was counted.
  - Its four-arm oracle showed the serial Huffman scan masking emission's gain at 10 workers.
  - It found that the scanner does only the Huffman decode; MTF/RLE2, inversion and emission run in the workers.
  - It set mathematical targets T1–T6 in docs/journal/2026-11-24-algorithm-level/math-targets/.
- docs/journal/2026-11-20-carbon-depth-audit.md. An earlier cost model retrodicted 13 of 13 outcomes. The audit showed that this was a fit with hand-chosen constants, not a prediction, and that a fair blind test needs the model frozen first. It also priced Chiang-style list ranking.

Say what has changed since 24 November that bears on its conclusions: the shipped Open decoder and its four lanes, the station-balance measurements, the residual census, the two-byte transfers. Then say whether its formulation still stands, and correct it where it does not. Before writing any part of your answer, search the prior records for it with `python3 frontier/tools/frontier.py evidence TERM`.
````

The pattern behind this deserves a fix of its own. Today alone we have re-derived three November results: the two-byte step, the hold-out discipline and the problem formulation. The repository has the search (`frontier.py evidence`), but neither our prompts nor the swarm briefs require using it before proposing. I can add that requirement to the synthesis programme and the campaign notes if you want it.

I've committed this response and your message to the journal as `walk-free-decoding-and-prior-formulation.md`.
