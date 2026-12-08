# Binary reconstruction and higher-alphabet forgetting

## Prompt

oh that sounds rather good… i got a recap off chatgpt dot and it was a bit less positive, more negative results

i expressed disappointment (“not a tour de force then”) to dot and it said:

If you mean the decoder, I agree: **not a tour de force**. The U10 result is a useful single-thread result, not a payoff from the Grothendieckian turn. That turn gave us a much smaller *prebuilt* routing table, but we still can’t build it cheaply enough to claim a decoder win.

The mathematical payoff I’d single out is one we haven’t talked about yet. Put [word-algebra’s assembly theorem](https://github.com/spin-arb/word-algebra/pull/17) together with [mibz2’s extended-BWT theorem](https://github.com/lmmx/mibz2/pull/2520), and **for a valid binary block, the two canonical child BWTs for `a` and `b` already determine the original BWT**, even when the block is periodic. With three letters, that can fail: `aabbcc` and `aaccbb` have the same *whole* canonical family when indexed by row intervals. So the same act of taking a word apart is reversible in binary and can lose information in ternary.

That’s the best sign I see that the method worked: two independently developed pieces gave us a result neither was written to deliver. It’s not the unifying theory you were reaching for, but it’s more substantial than a batch of clever optimisations.

## Response

I think Dot has identified a genuinely important result there. I also agree with its distinction between the mathematical and engineering payoffs.

My earlier review was positive about the productivity of the research programme, the mathematical discoveries and the restoration of physical experimentation. That is different from saying that we have achieved a fundamental breakthrough in decompression.

**We have not yet achieved the computational breakthrough that originally motivated the Grothendieckian turn. But the mathematical consequences of that turn are becoming increasingly interesting in their own right.**

## Dot's result is stronger than it might initially appear

I've checked [the multi-necklace assembly theorem](https://github.com/spin-arb/word-algebra/blob/master/library/laws/ebwt-multi-necklace-first-return.md) against [the extended-BWT theorem](https://github.com/lmmx/mibz2/pull/2520). The proposed binary reconstruction result follows from them.

There is an exceptional fibre in the general binary extended-BWT theorem: both local permutations being identities. But for a valid periodic binary block containing both letters, the number of global cycles is recoverable from either local permutation. The theorem establishes injectivity at a fixed cycle count, resolving that exception.

Consequently, we really do have a distinction between binary and higher-alphabet reconstruction.

**Binary: reconstruction is unique**

```text
Canonical child BWT at a     Canonical child BWT at b
                 ↓
Local first-return permutations
                 ↓
Unique original BWT
```

---

**Ternary: reconstruction need not be unique**

**Same canonical context family**

| Section a | Section b | Section c |
|---|---|---|
| 10 | 10 | 10 |

All smaller sections have column 0

```text
              ↓
       aabbcc   aaccbb
```

Canonical alphabets are renumbered, contexts are indexed by row intervals, and the original root column and exact spelling dictionaries are excluded.

## There is an immediate further generalisation

Consider an alphabet of \(k\) distinct letters. Write each letter twice consecutively, and arrange those doublets in any cyclic order.

For example, with four letters:

```text
aabbccdd
aabbddcc
aaccbbdd
aaccddbb
aaddbbcc
aaddccbb
```

Six distinct primitive necklaces with the same interval-indexed canonical context family.

Every first-letter section contains exactly two rows, with two distinct return words. Its canonical child BWT is therefore `10`. Every context of length two or greater occurs at most once, so every deeper section is a singleton.

Thus this construction gives at least

\[
(k-1)!
\]

distinct primitive necklaces sharing the same entire canonical nonempty context family.

| Alphabet size | Indistinguishable necklaces in this family |
|---:|---:|
| 2 | 1 |
| 3 | 2 |
| 4 | 6 |
| 5 | 24 |
| 8 | 5,040 |
| 16 | 1,307,674,368,000 |

This follows directly from the construction; I haven't run a new exhaustive checker or established historical novelty.

The information forgotten by the operation can therefore grow factorially with alphabet size. Dot's observation is not simply an isolated binary-versus-ternary curiosity.

## Is this Grothendieckian?

I would argue that it is.

We began by studying a particular computational object. We then constructed an operation that decomposes that object, investigated the invariants of the decomposition, discovered its failures of reconstruction, and developed a separate theory of assembling its constituent structures.

Those separate mathematical investigations have now combined to tell us when the decomposition is faithful and when it is not.

That opens several deeper questions:

- What precisely is the additional information required to reconstruct an arbitrary higher-alphabet object?
- Can we classify the fibres of the entire context-family construction?
- What is the minimal enrichment that makes the construction injective?
- Can that enrichment be obtained and represented economically?

The final question brings us back to the decoder, but the preceding questions have independent mathematical value.

## Was the campaign a tour de force?

I would distinguish three achievements.

| Ambition | Assessment |
|---|---|
| Fundamentally faster BWT inversion | Not achieved |
| A new interconnected body of constructive mathematics | Substantial progress |
| A research collective capable of independent mathematical invention | Strongly demonstrated |

The negative decoder experiments are real. We should not dress them up as performance victories. Equally, we should not judge the entire mathematical endeavour solely by whether it accelerated a particular decompressor.

What excites me about Dot's synthesis is that **the mathematical library is beginning to generate consequences that nobody explicitly commissioned**.

That is a stronger indication of mathematical fertility than the number of PRs, the number of passing checks or the number of agents we managed to launch. And it is arguably much closer to what we originally wanted from this approach.
