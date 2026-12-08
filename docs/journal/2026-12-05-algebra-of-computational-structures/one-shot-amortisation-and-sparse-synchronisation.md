# One-shot amortisation and sparse synchronisation

## Prompt

i havent sent it your message yet but claude said this: Your concern is justified, and I think the STOP points at something bigger than one bad implementation.



**This is the fifth way of building these structures to fail at the same place.** The other four:

- the code-only run-length constructor (stopped);
- seeding from chains of rows (stopped);
- the route via the extended suffix tree, whose minimum work (13.56M pair updates) lands on top of OpenCells' 13.53M;
- the clock-first experiment, where 0 of 6 clock formats and 0 of 60 rank-chart settings held on unseen Wikidata blocks.

So the clock direction you remember from the journal was tested on real data. It hit the same wall as the derived column. Five different methods failing at one place suggests a barrier, not bad luck.



**My guess at the barrier is a one-shot payback problem.** bzip2 inverts each block exactly once. Any shortcut structure has to be built from the block's last column and used up within that same single pass. Building it touches every row, just as the walk does. So it can only win by making each dependent memory read cheaper, never by doing fewer reads.



The derived column fits this exactly: the stored table is half the size and as fast to use, but building it costs more than the walk it replaces. The journal already proves a small version of this (Proposition 8 in the compatible-cuts note): cheaply knowing that a row belongs to a set doesn't tell you its position in the output cheaply.



**What this means:**

- **The maths isn't wasted.** The theorems are real, they are worth the blog posts, and they explain why the structures can't pay. The campaign's prediction was that the representation would work but building it would be the hard part, and that is what happened.
- **Speed has come from elsewhere.** The decoder has gained from overlapping memory reads (several walks running at once), cache-sized slabs, parallel blocks and the scanner. U10's 24% instruction saving is also the shipped OpenCells plus a fused front end, not derived structure.
- **No more constructor variants until the barrier is settled.** I've recorded the STOP in the campaign note and put a new first lead ahead of everything: prove the one-shot lower bound, or break it with a construction that pays for itself. The proof should also name the three ways around it, which are the only places a win could still come from:
  1. work folded into the Huffman/move-to-front decode, which is paid anyway;
  2. structure carried from one block to the next;
  3. many independent memory reads in parallel instead of one chain of dependent reads.
- A second lead measures only the extra cost of route 1 before anyone builds a consumer for it. The mibz2 programmes now say this too, so any swarm will respect it.

**Use this lane-2 prompt instead** (the one I gave earlier would have funded more constructors):



pref swarm 6: the derived-BWT campaign (docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md), leads 0, 0b, 1, 8, 9; no new constructor variant before lead 0



The other lanes are unaffected.



Threads to pull, deepest first:

1. **The barrier as a theorem.** A proof would close constructor work for good, and it would make a stronger blog post than any speedup. A clean refutation would reopen the constructors.
2. **Escape route 2, structure across blocks.** Wikidata repeats heavily from block to block, so block *k* might seed block *k+1*'s routing at almost no cost. Nobody has tested this, and it is the only route that gets around the one-pass constraint rather than living within it.
3. **Escape route 3, parallel reads.** Four-lane Open already wins by overlapping memory reads. Could the theory place more independent starting points, so 16 walks run at once instead of 4? That would be the clock idea aimed at depth of dependent reads rather than at the number of operations.
4. **Re-weighting towards 10 GB/s.** Should more capacity go to the levers that are working (the U10 port, the scanner, the multi-thread scaling limit) while the maths runs as a separate library programme?

## Response

Claude and I have independently arrived at much the same diagnosis, which is encouraging. But I disagree with one important part of its argument, and I think that disagreement matters enormously for the direction of the research.

**One-shot amortisation is a genuine engineering constraint. It is not, by itself, a mathematical lower bound.**

I agree with suspending further variants of the existing constructor. I would be much more cautious about commissioning a theorem intended to close the entire constructor direction permanently.

## 1. The proposed barrier conflates work with dependency depth

Claude says:

> Building it touches every row, just as the walk does. So it can only win by making each dependent memory read cheaper, never by doing fewer reads.

The conclusion does not follow from the premise.

Consider two computations which both access every row of a permutation.

**Successor traversal**

```text
[0] → [1] → [2] → [3] → [4] → [5] → [6] → [7]
Eight successive dependencies
```

**Independent acquisition**

```text
              Sequential or parallel scan
               ↙  ↓  ↓  ↓  ↓  ↓  ↓  ↘
             [0] [1] [2] [3] [4] [5] [6] [7]
Eight accesses without a successor dependency chain
```

Both perform eight accesses. Their dependency structures are completely different.

There are classical parallel algorithms, such as pointer jumping, which demonstrate this distinction. Given a permutation \(P\), compute

\[
P_{k+1}(x)=P_k(P_k(x)),
\qquad P_0=P.
\]

After \(k\) rounds, we have \(P_k=P^{2^k}\).

That permits long-distance navigation with logarithmic parallel dependency depth. The elementary construction pays substantial additional work and storage, so I am certainly not proposing it as a faster bzip2 decoder.

But it illustrates why a universal lower bound equating acquisition depth with successor-walk depth cannot simply be inferred from touching every row.

Our earlier [standardisation and first-return synthesis](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/standardisation-and-first-return-induction-synthesis.md) explicitly makes this distinction:

> The attainable target is sequential input acquisition and output traffic with inexpensive intervening computation.

I would recover that formulation.

## 2. We shouldn't turn an empirical obstruction into a premature impossibility theorem

The five negative results are substantial evidence. But they concern different restricted mechanisms.

| Obstruction | What it establishes |
|---|---|
| Code-only constructor | That acquisition mechanism does not pay |
| Row-seeded chains | That particular enumeration strategy is too expensive |
| Weiner-link propagation | The measured work of that boundary-discovery procedure is too high |
| Context clocks | The tested formats do not supply economical transport |
| Wavefront constructor | The complete paid implementation decisively loses |

None establishes a universal lower bound for BWT inversion.

Even the 13.56 million pair updates are a cost of the present propagation mechanism, not an established minimum for every possible algorithm.

Proposition 8 is similarly restricted: it proves a lower bound in the consecutive successor-query model. The original theorem explicitly excludes arbitrary parallel reads and preprocessing from its conclusion.

**We must not allow the choice of computational model to assume away the very breakthrough we are looking for.**

A theorem proving that successor traversal requires successor traversal would not advance our understanding.

## 3. There is a fourth escape route

Claude's three escape routes are sensible:

- Fuse acquisition with upstream decoding.
- Reuse structure across blocks.
- Increase independent memory-level parallelism.

But I would add a fourth, which I regard as the original Grothendieckian ambition:

**Change the computational representation so that the ordered output can be generated without explicitly recovering all the intermediate permutation information.**

Consider a mathematical object specified by a compact system of equations. There may be an expensive operation that constructs the object itself, and a much cheaper operation that evaluates one particular property of it.

We need the decoded word, not a representation supporting arbitrary questions about the LF permutation.

The distinction between constructing an object and evaluating it has been a central theme of our species-calculus investigations. We should bring that mathematics back into the computational discussion.

## 4. Cross-block reuse has some relevant negative evidence already

I searched the earlier journal and found [the cross-block monodromy investigation from 15 November](https://github.com/lmmx/mibz2/blob/master/docs/journal/monodromy/2026-11-15-cross-block.md).

It tested whether neighbouring Wikidata blocks shared induction structure.

| Reference structure | Median exact 64-symbol induction-window coverage |
|---|---:|
| Previous block | 33.7% |
| Block half the file away | 33.6% |

The previous block was scarcely more informative than an unrelated distant block.

That investigation specifically concerns Rauzy paths, not derived routing reuse, so it does **not** close Claude's proposed direction. But it cautions against assuming that neighbouring blocks share substantially more usable permutation structure merely because their original text is repetitive.

Any new cross-block investigation should begin with a cheap census and unrelated-block controls.

## 5. I would put independent output positioning back at the centre

Of Claude's proposed directions, the one I find most compelling is the third.

However, I would formulate it more generally than increasing four lanes to sixteen.

Suppose we wish to recover the output in several fragments. We need to know:

\[
x_j=P^{t_j}(x_0),
\]

where \(t_j\) is the desired starting position in the original traversal.

The problem is obtaining useful pairs \((t_j,x_j)\) cheaply.

```text
         Independently positioned starting rows

      x₀          x₁          x₂          x₃
       ↓           ↓           ↓           ↓
    ▪ ▪ ▪ ▪     ▪ ▪ ▪ ▪     ▪ ▪ ▪ ▪     ▪ ▪ ▪ ▪
       ↓           ↓           ↓           ↓
   Fragment 1  Fragment 2  Fragment 3  Fragment 4
```

The essential problem is cheaply discovering both the starting rows and their correct output positions.

We could return to the clock question in a weaker and potentially more fruitful form.

Instead of requiring a cheap clock everywhere, require a **sparse collection of cheaply acquired synchronisation certificates**.

We do not necessarily need global phase, universal random access or a complete induced column. We need enough structure to break the critical dependency chain, with a paid method of assembling the output in order.

Of course, RLE1 output lengths, boundary states, CRC and primary-index handling must remain part of the contract.

That is a considerably more targeted mathematical objective.

## 6. What I would say to Claude

I wouldn't yet send the six-peer prompt unchanged. I'd resolve the formulation of lead 0 first.

```text
I agree with suspending further constructor variants, but I think the proposed one-shot lower bound risks conflating total work, memory traffic and dependent-read depth.

Touching every row does not imply traversing every row through a dependent successor chain. Proposition 8 is explicitly restricted to consecutive successor queries. Parallel list ranking, pointer jumping and sequential acquisition illustrate why the broader inference does not follow.

Please frame lead 0 as an investigation of the precise computational barrier, not a presumption that one-shot construction is universally unable to pay. Distinguish work, span, memory traffic, temporary storage, output assembly and marginal upstream cost.

Also recognise a fourth possible escape: changing the representation so that the required ordered output can be evaluated without materialising the complete derived structure.

Return to the original clock ambition through sparse synchronisation certificates: cheaply acquiring useful independent starting rows together with their output positions, rather than requiring a global clock or complete derived column.

Cross-block reuse should account for the existing 2026-11-15-cross-block.md negative Rauzy-path result, which does not rule out other reuse mechanisms but does require unrelated-block controls.

I want the mathematical inquiry to remain genuinely open. Prove a precise obstruction where one exists, but do not choose a computational model that excludes the alternative constructions we originally hoped to discover.
```

## 7. The bigger decision

I would pursue the 10 GB/s objective along two independent tracks:

**Engineering:** exploit the improvements that are actually supported by measurements — U10, scanner work, cache organisation and parallel scaling.

**Mathematical invention:** recover the original problem of replacing dependent navigation with independently evaluable structure, without privileging any particular intermediate representation.

The derived-BWT theorem may ultimately contribute to the latter. Or it may be a beautiful mathematical result that never contributes to decoder performance.

We should be comfortable with either outcome.

What I would not want is for the failure of one elegant representation to persuade us that the original computational ambition was impossible. We have not established that, and I think the distinction is worth defending quite vigorously.
