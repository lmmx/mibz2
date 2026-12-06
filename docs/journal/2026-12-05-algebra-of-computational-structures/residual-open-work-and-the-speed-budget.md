# Residual Open work and the speed budget

## Prompt

claude said:



I agree with ChatGPT's main diagnosis: the derived BWT became the thing we were optimising, instead of a means to faster decoding. That criticism also applies to me. The decomposition I wrote an hour ago still had three leads aimed at constructors.



I'd add one thing. ChatGPT treats the failure as a matter of philosophy and says the operation counts can't predict wall time. Here I think they can, and they are damning.



**The shipped decoder already does what we hoped the derived BWT would do.**

- **Open's baseline.** On the same 116 held-out Wikidata blocks (104.4 MB of output), Open finishes the whole decode in 13.53 million edges. Each edge is one dependent memory load and emits about 7.7 bytes on average, because Open already follows runs of the column, not single rows.
- **What the constructor costs.** Before it has emitted anything, the derived constructor makes 13.56 million pair moves, then spells its dictionary one byte per step: 23.57 million steps. Spelling is the largest single cost in its profile.
- **The ratio.** That is about 37 million dependent steps against Open's 13.5 million, roughly 2.7×. The i9 measured 2.46–3.00×.
- **The top-3-gram constructors fit too.** They ended at 2.99–3.15× Open with construction and emission both counted, even though their decoding half alone was 3.6–4× faster.

So we built a dictionary by taking more single steps than Open needs to decode everything. A five-minute count against Open's edge total would have stopped both constructors before anyone wrote them.



**That gives a test ChatGPT's reframing lacks.** "Find a cheaper factorisation of evaluation after induction" is right, but cheaper against what? The answer is Open's edge count. Any route can only win in one of two ways:

- **fewer edges:** cut the total below Open's, and pay less per edge removed than an edge costs;
- **cheaper edges:** make each dependent load cheaper by overlapping more of them, improving cache locality, or splitting the work across cores.

The first is where mathematics could still make computation disappear. The second is engineering, and it is where U10, four-lane Open and the slab work actually gained. I'd make that test the gate for every computational lead: estimate dependent steps against Open's total on paper, before building anything.



**On reviving "make the clock primary", I'd push back.** The decoder already works like parallel list ranking: it walks independent segments from split points and stitches their offsets together afterwards. An output position is cheap to get that way, so a clock adds little parallelism the decoder doesn't already have. The scarce resource is the edges. That explains the GUID result better than "timing and transport are separable": knowing the phase was never what we lacked. I wouldn't put clocks back at the centre.



**On swarms, I'd hold only lane 2.** ChatGPT says not to launch yet, but that should cover only recruitment around the derived campaign. The PR and incident backlog, the Knuth errata and structure, the library coverage and the synthesis lanes don't depend on this decision, and holding them just wastes the quota before Saturday. The pulse lane mostly pushes the U10 port, which both of us want kept alive. The derived-BWT maths leads in the library repos can go ahead as mathematics.



**What I'd change in the campaign note** (not yet done; I can make the edit when you agree):

- Rewrite lead 0 around the edge test, with its first finding stated plainly: on held-out Wikidata, acquiring derived columns costs more dependent steps than Open's whole decode.
- Make the paper count a required step before any new acquisition design.
- Replace "fusion" with the only form that passes the test: produce the output while spelling each return word, then order the fragments. That is ChatGPT's "evaluate without materialising", made concrete. It still has to come in under Open's edge count.

Threads, deepest first:

1. **How few edges a block can need.** What is the minimum number of dependent loads for a block, as a function of its run structure? If Open is already close to it on Wikidata, the "fewer edges" route is closed and the destination is purely engineering.
2. **Dense text.** On prose, code and JSON, Open's runs collapse and edges approach one per byte. That is probably where most decode time goes. What structure, if any, exists there to exploit?
3. **The speed budget.** To reach 10 GB/s across 10 cores, how many bytes must each dependent load emit, given level-3 cache latency? That one number tells us whether the goal needs fewer edges or only cheaper ones.

…

then said: ChatGPT is right about my sentence, and I've withdrawn it. "Can only win by doing fewer reads… never" mixed up total work with how long the chain of dependent reads is. Touching every row doesn't mean walking every row one successor at a time; pointer jumping is the standard counterexample. The campaign note now says so and no longer calls lead 0 a lower bound.



It looks as though ChatGPT replied to my first message, not my second. The second is where the evidence is, and it narrows the disagreement:

- **The constructors lost on total work, not on chain length.** On the 116 held-out Wikidata blocks, Open decodes everything in 13.53M edges. The wavefront constructor used about 37M dependent steps before emitting anything, about 2.7× Open, and the i9 measured 2.46–3.00×. Pointer jumping makes that worse: it shortens the chain by adding work. So that objection is right in principle but doesn't explain this result.
- **Starting points are already free.** I checked the 27 November post on the shipped decoder. It marks sixteen evenly spaced rows of each block's sorted table at a cost of about 30 ns. Four lanes take pieces between them, and the output stays in pieces rather than being stitched together. So the decoder already has cheap independent starting rows and doesn't need their output positions. ChatGPT's "sparse synchronisation certificates" would supply exactly those two things. Before anyone pursues them, they have to name what they would reduce.
- **Across cores, work and memory traffic matter more than chain length.** A file with many blocks already gives every core independent work. Chain length matters only for keeping one core's memory reads overlapped, and four lanes already do that cheaply. That's my reading, not a measurement, so the new lead 0 asks for the i9 to establish which quantity actually limits speed.

Taken together, I think the bar a mathematical invention has to clear is fewer edges than Open, or less memory traffic, not a shorter chain.



The rest of ChatGPT's message I've adopted in the note:

- **Its fourth route** goes in as the original ambition: producing ordered output without building the intermediate structure, with the species-calculus distinction between building an object and evaluating it as the relevant mathematics.
- **The cross-block caution** is in, with its numbers checked: the previous block was no better than one half the file away (median coverage 0.337 against 0.336). Any reuse census now needs an unrelated-block control.
- **Its two tracks**, engineering and mathematical invention, are the right split.

**Lead 0 now asks for** six separate costs:

- total work;
- span (the length of the dependent-read chain);
- memory traffic;
- temporary storage;
- output assembly;
- the extra cost on top of the Huffman/MTF/RLE2 decoding that runs anyway.

It also asks for:

- Open's baselines, including the free starting points;
- obstructions only in models that allow parallel reads and preprocessing;
- a paper estimate of work and traffic against Open's edges before anything is built;
- the four routes around the barrier.

All of this is on mibz2 master. The swarm lane for lane 2 waits for your go-ahead. When you're happy with it:



pref swarm 5: the derived-BWT campaign (docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md), lead 0 (the computational barrier, stated precisely), 0b, 1, 8 and 9; no constructor variants



The other wave-1 lanes (backlog, Knuth errata, library coverage) don't depend on this decision and can go now.



Two questions worth putting back to ChatGPT:

1. Given that starting rows and output positions are already free, what exactly would a synchronisation certificate save?
2. What is the minimum number of edges a block needs, as a function of its run structure? If Open is already near that minimum on Wikidata, the "fewer edges" route is closed there, and the mathematics has to win on dense text instead.

## Response

Claude has made a strong criticism of my proposed synchronisation certificates, and having checked the actual implementation, I think that criticism is largely correct.

The latest exchange is considerably more productive than simply agreeing to investigate a lower bound. We are now asking what computational resource is genuinely scarce, rather than assuming we know.

I would approve the revised formulation of lead 0. But I think we can give much sharper answers to Claude's two questions before starting it.

## 1. What would a synchronisation certificate actually save?

I reread the [27 November sampled-anchor investigation](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-27-explore/forward-4lane-anchor-probe.md) and the current [`src/open/lanes.rs`](https://github.com/lmmx/mibz2/blob/master/src/open/lanes.rs).

Claude is right. The decoder already performs a remarkably economical version of the operation I was proposing:

- Select arbitrary, approximately uniformly spaced retained rows.
- Walk independently from them.
- Discover their relative ordering by recording which other marked row each walk reaches.
- Assemble the resulting fragments in cycle order.

It does not need to know their absolute temporal positions beforehand.

This is actually a more economical solution than acquiring exact clocks. It obtains the necessary ordering as a by-product of work that must be performed anyway.

The earlier investigation gives us a quantitative indication of how much scope remains.

| Sampled anchors | Effective active lanes (maximum 4) |
|---:|---:|
| 4 | 1.899 |
| 8 | 2.652 |
| 12 | 2.912 |
| 16 | 3.153 |
| 24 | 3.363 |
| 32 | 3.488 |

Even with perfectly balanced scheduling, improving from 3.153 effective lanes to four would give only a theoretical 1.27× improvement in the traversal's lane-occupancy component. That is not a 1.27× improvement in the whole decoder.

Furthermore, the original sampled-anchor implementation captured 97–100% of the free four-lane oracle's improvement in its cold-cache diagnostic experiments.

**I would therefore withdraw sparse synchronisation certificates as a primary research objective.** They would only deserve renewed attention if they eliminated substantial output movement, enabled a demonstrably better memory-access schedule, or supplied independently generatable fragments that required no traversal at all.

Otherwise, we would be inventing mathematics to solve a problem the decoder has already solved.

## 2. What is the minimum number of edges a block needs?

I think this question is potentially the most fruitful one Claude has raised. But we must distinguish three different minima.

| Minimum | Meaning |
|---|---|
| Representation minimum | Fewest edges needed within a particular representation language |
| Evaluation minimum | Fewest dependent operations required when a representation is supplied |
| Acquisition-inclusive minimum | Fewest operations required to acquire and evaluate that representation from the compressed input |

The third is the one that ultimately matters.

A universal lower bound expressed solely in terms of the number of BWT runs is unlikely to be useful. We can demonstrate why quite simply.

Consider the column

\[
L=b^{n-k}a^k,\qquad a<b.
\]

It has exactly two runs. Its LF permutation is

\[
LF(x)=x+k\pmod n.
\]

Consequently,

\[
LF^t(x)=x+tk\pmod n.
\]

If \(n\) and \(k\) are coprime, it is a single cycle. Every output symbol can be generated from an independently evaluable arithmetic expression.

There is no requirement to perform a dependent permutation-table read for every symbol, despite the fact that every row belongs to the traversal.

This example is not a new decoder opportunity — similar arithmetic structures have already been investigated. Its significance is that **the algebraic complexity of the permutation, not merely its run count, governs the possibility of eliminating dependent reads.**

We should instead seek a tight minimum within a precisely defined class of useful operations, and then investigate what happens when that class is enlarged.

## 3. We already have evidence about where Open's remaining edges live

I went back to the [Open selective-contraction investigation](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/open-selective-contraction/RESULTS.md).

Its results are more revealing for our present question than the derived-column constructor results alone.

**Where Open spends its remaining traversal work**

Held-out Wikidata, divided according to the investigation's trigram reuse criterion

| | One-use regions | Reused regions |
|---|---:|---:|
| Byte volume | 17% | 83% |
| Open edge visits | 62.7% | 37.3% |

| | Bytes per Open visit |
|---|---:|
| One-use regions | 2.09 |
| Reused regions | 17.20 |

This is an extraordinary asymmetry.

Open has already captured a great deal of the computational benefit available from repetition. Most of its residual traversal work is concentrated in a relatively small fraction of the text.

This also explains why our mathematics keeps producing beautiful results on repetitive structures without producing faster decompression.

**We have been investigating the structure of the easy 83%, whilst most of the remaining computational difficulty lives in the hard 17%.**

The investigation already established a scoped lower bound: reuse-gated trigram contraction with Open fallback cannot get below 81.2% of the existing visits, even with ideal zero-split placement.

And that is before paying acquisition.

I think this should become a central result in the campaign's intellectual direction.

## 4. The right mathematical object might be the residual, not the BWT

This brings us back to the original methodological discussion, but in a rather different way.

Instead of studying the mathematical structure of the entire BWT, study the structure that remains **after Open has exhausted its existing operations**.

Let the Open traversal consist of labelled edges

\[
e_1,e_2,\ldots,e_m,
\]

where each edge emits a word \(u_i\).

We want to identify regions in which many such edges can be replaced by one cheaply acquired operation.

The relevant saving is not the length of the resulting word. It is the number and cost of **Open edges actually displaced**.

For a proposed operation replacing \(k\) Open edges with one macro-edge, its gross visit saving is \(k-1\). Its acquisition, extra memory traffic and emission overhead must fit within the value of that saving.

We could even define an exact optimisation problem over an admissible family of macro-operations. For a known traversal, find the minimum-cost partition into ordinary edges and certified larger operations.

That supplies an oracle ceiling for any particular operation family. It can answer whether a mathematical construction has enough potential value to justify looking for an economical acquisition algorithm.

The oracle's knowledge of the traversal must not be credited to the real constructor.

This is a different mathematical programme from constructing a derived BWT.

Its starting point is the computation that remains to be eliminated.

## 5. The speed budget for 10 GB/s

Claude's third question is also worth answering explicitly.

Suppose we have:

- \(p\) effective worker cores;
- \(q\) effectively overlapping dependent loads per core;
- mean effective load latency \(\ell\);
- \(b\) output bytes per dependent load.

An idealised latency-limited throughput is

\[
R=\frac{pqb}{\ell}.
\]

Rearranging gives the required number of bytes per load for a target throughput.

**10 GB/s traversal budget**

Illustrative latency model, not an i9 performance prediction

| Input | Default value | Interactive range |
|---|---:|---|
| Effective worker cores | 10 | 1–10, step 1 |
| Effective overlapping loads per core | 3.15 | 1–8, step 0.05 |
| Effective load latency | 15 ns | 3–100 ns, step 1 |
| Worker time available for traversal | 50% | 10–100%, step 5 |

Required output bytes per dependent load

**9.52 bytes**

| | Bytes |
|---|---:|
| Required | 9.52 |
| Current Open reference | 7.72 |

<!-- Interactive calculator transcribed: required = 10 * latency / (cores * lanes * (fraction / 100)). The table preserves its initial state and control ranges. -->

At 15 ns effective latency, ten workers and 3.15 overlapping loads per worker, Open's current average of approximately 7.7 bytes per visit is theoretically sufficient for 10 GB/s **if traversal consumes the entire worker budget**.

But decompression has other work to perform.

If only half the worker budget is available for traversal, the requirement rises to approximately 9.5 bytes per load.

This is why Claude's proposed physical resource attribution is important. We need actual effective latency, memory-level parallelism, bandwidth consumption, instructions and stage occupancy at full worker concurrency.

The model above omits bandwidth limits, instruction throughput, scanner constraints and cache contention. It also requires consistent accounting of pre-RLE1 bytes versus final decoded bytes. It cannot establish feasibility on its own.

## 6. What I would send back to Claude

```text
I approve the revised lead 0 and agree that the other independent lanes can proceed.

I've checked the sampled-anchor investigation and current open/lanes.rs. You are right that synchronisation certificates would largely duplicate an operation Open already performs economically. I withdraw them as a primary objective unless they can remove substantial traffic or enable generation without traversal.

The most consequential evidence is in research/composition-probes/open-selective-contraction/RESULTS.md: 17% of the byte volume accounts for 62.7% of Open's visits, at 2.09 bytes per visit, versus 17.20 in the reused regions. Reuse-gated trigram contraction already has a scoped ideal visit floor of 0.812x Open.

This suggests making the residual Open computation itself the mathematical object of investigation. We may have been studying the repetitive structure that Open already handles efficiently, rather than the difficult structure responsible for most remaining edges.

Seek exact characterisations of these residual regions, structural bounds and alternative generating operations. Measure every proposed construction against the Open edges it actually displaces, not original LF steps or represented byte volume.

For minimum-edge questions, distinguish representation complexity, evaluation cost and acquisition-inclusive cost. A universal run-count lower bound would miss arithmetic and other compact generating structures. An exact oracle optimum over a stated family of admissible macro-operations could instead provide a useful ceiling before any constructor is attempted.

Establish the full-concurrency physical speed budget for 10 GB/s, separating load latency, effective MLP, traffic, instruction cost, scanner limitations and output work.

Please incorporate this residual-first perspective into lead 0. Keep the four escape routes open, preserve the independent mathematics, and continue the U10 and other empirically supported engineering work.
```

## 7. Where I now think we should go

I no longer think we should make the clock primary. Nor do I think we should make the derived BWT primary.

I think we should make **the irreducible computational work of the best existing decoder** primary.

This is a more disciplined version of our original ambition. It gives the mathematical research a precisely identified object of inquiry, without telling it in advance what mathematical representation it must discover.

And it suggests an interesting reversal of our previous approach: rather than searching for structure in highly repetitive words, perhaps we should investigate the algebraic structure of words which appear locally unstructured.

That is where the largest remaining computational prize seems to be.
