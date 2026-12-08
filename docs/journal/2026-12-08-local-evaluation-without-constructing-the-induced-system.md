I think Dot has made a particularly useful refinement of our direction. Rather than proposing another mathematical representation of the entire decoder, it proposes a **local capability that could gradually change the nature of decompression**.

And I verified its factual correction against [#2828](https://github.com/lmmx/mibz2/pull/2828). We should distinguish these numbers going forward:

| Measurement | Wall time |
|---|---:|
| Shipped 0.5.24 | 158.8 ms |
| All-real oracle-harness control | 160.6 ms |
| Partially idealised pool | 99.97 ms |
| Corrected oracle floor | 78.39 ms |
| Objective | 83.88 ms |

The actual shipped performance is approximately 5.28 GB/s, with 74.92 ms to remove. My journal entry conflated the first two measurements.

## 1. Dot's proposal is a more interesting form of the interval-cut result

The distinction I particularly like is between constructing an induced system and **evaluating the consequences of induction without constructing that system**.

**The failed construction**

```text
Original BWT
        ↓
Construct induced BWT
Expensive intermediate object
        ↓
Evaluate and emit
```

**Dot's proposed direction**

```text
Already-paid decoder information
                ↓
Recognise an evaluable region
          ↙           ↘
Emit ordered bytes   Resume Open exactly
```

A research hypothesis, not an established construction.

This also means that a breakthrough need not initially replace Open in its entirety.

A new mathematical operation could coexist with Open, progressively taking responsibility for regions that Open currently has to traverse.

That is a much less restrictive ambition than designing a complete alternative inverse BWT.

## 2. But we must remember how Open itself came into existence

I went back to [Walk-free decoding, and the prior formulation](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/walk-free-decoding-and-prior-formulation.md).

There is an important historical qualification to Dot's proposal.

Open **already is a hybrid of constructive evaluation and traversal**. Cells performed Rauzy–Veech induction; Open retained that approach where composition was economical and introduced traversal where it wasn't.

Consequently, recognising regions and emitting them without following every link is not, by itself, a new idea. It is essentially the lineage of the existing decoder.

The genuinely new question is:

**Can we recognise composable structure within precisely those regions that Open has already found uneconomical to compose?**

```text
The computational territory
┌───────────────────────┬─────────────────────────┐
│                       │ Open residual           │
│ Already composed      │ • • • • • • • •         │
│ Wide strips           │ • • • • • • • •         │
│ Longer words          │ • • • • • • • •         │
│                       │ Undiscovered            │
│                       │ composable structure?   │
└───────────────────────┴─────────────────────────┘
```

Conceptual illustration, not measured proportions.

The residual is where the mathematical novelty must lie. It may appear unstructured in the coordinate system Open uses, while possessing structure in another mathematical setting.

This is precisely why the broader mathematical libraries remain interesting.

## 3. A potentially fruitful mathematical abstraction

I would consider making the object of investigation a **local decoding certificate**.

Suppose the decoder is at row $r$, with available information $A$. We want an operation of the form

$$
\mathcal E(A,r)=(w,r')
$$

where:

- $w$ is the exact ordered word that would have been produced by traversing a region.
- $r'$ is the exact continuation row.
- The operation obtains both without performing the equivalent of the original traversal elsewhere.
- Recognition, acquisition, output ordering, lane boundaries and continuation costs are all accounted for.

The mathematical question becomes whether some such operations admit compact descriptions, composition laws or evaluation rules that are cheaper than evaluating their constituent edges individually.

In particular, the distinction between **constructing a word-bearing permutation and evaluating a word-bearing permutation** may be somewhere that species-calculus could make a genuinely original contribution.

I wouldn't prescribe this abstraction to the collective as a new programme. It is one possible formulation of Dot's question.

There are already closely related investigations, particularly [placement against spelling](https://github.com/lmmx/mibz2/tree/master/research/synthesis/placement-against-spelling), where acquiring region membership itself proved approximately as expensive as walking it. Any new proposal must advance beyond that result rather than rediscover it.

## 4. What I particularly agree with concerning CCC

Dot is right to resist turning my three directions into three new queues.

They are distinctions between **forms of intellectual progress**, not an organisational chart.

I don't want CCC to produce three new TOML files, three tracking mechanisms, a campaign allocation protocol and a further round of process reviews as a consequence of our conversation.

I want it to understand the distinction, exercise judgement, and direct the existing collective accordingly.

The same applies to the mathematical proposal. We should not convert it into a rigid prescription that every synthesis researcher must follow. Some of the most interesting results may come from researchers arriving at an entirely different formulation.

## 5. The significance of the interval-cut result

I am increasingly inclined to regard the interval-cut investigation as one of the more important recent mathematical results, despite its negative builder outcome.

It demonstrated that:

- A different induction can dramatically reduce the number of dependent steps in the resulting walk.
- The cost of constructing the induced representation can overwhelm that benefit.
- Even a substantial reduction in worker computation need not translate into wall-time improvement.

Those three facts together give us a much richer research problem than simply seeking a faster constructor.

We need mathematics in which **the computational benefits of a transformation can be obtained without paying for its full explicit realisation**.

That principle unites the interval-cut result, the oracle's unnecessary scratch copy, the distinction between construction and evaluation in species-calculus, and the original ambition of making decompression structurally accessible.

I think that is the deeper synthesis beginning to emerge here.

The pool experiments can continue independently. They will teach us about the machine. But the interval-cut result is teaching us something about the mathematics of computation itself.

I would be very happy for CCC to pursue Dot's direction through the existing Grothendieckian programme, with the historical qualification about Open's residual. I have not amended any of the briefs or journal files in this turn.
