# From decomposition to assembly: choosing the next mathematical direction

6 December 2026 — continuation of [the return-boundary theorem reviews](return-boundary-theorem-reviews.md). The owner prompt, initial ChatGPT response, supplied Dot and Claude responses, and subsequent ChatGPT response are preserved in chronological order. Prose and equations are verbatim; interactive illustrations are rendered as static Markdown. The computations and proposed directions are recorded as reported, not independently verified or commissioned by this archival commit. The period-transition generator mentioned in the final response is not included in this archive.

## Owner prompt

okie doke… so what are we doing now? that was a useful exercise to see where we all thought we should go, but it’s time to stop thinking and start moving off somewhere new (sending this to all agents)

---

## ChatGPT — initial response

I'd close this chapter of the investigation. We have a theorem, independent verification, an exact information-loss result and a computational direction that mibz2 can pursue separately. There is no need for another round of reviews.

**I want to move from the mathematics of decomposition to the mathematics of assembly.**

We've spent a considerable amount of time asking what structures emerge when we take a word apart. I want to reverse the question entirely: given a collection of independently specified word structures, when can they belong to the same word?

## The inverse problem

There is already a rather lovely obstruction here.

Take a cyclic binary word containing three `a`s and three `b`s. Each first-letter section has three rows. Each admits two possible cyclic orders.

Independently, we therefore have four combinations of local cyclic orders. But there are only three primitive necklaces with these letter counts.

I just checked their induced orders, using local row ranks starting at zero:

| Primitive necklace | Cycle on `a`-rows | Cycle on `b`-rows |
|---|---|---|
| `aaabbb` | (0 1 2) | (0 2 1) |
| `aababb` | (0 1 2) | (0 1 2) |
| `aabbab` | (0 2 1) | (0 2 1) |
| No realisation | (0 2 1) | (0 1 2) |

Two individually legitimate local structures cannot coexist.

**What forbids their assembly?**

There is a useful elementary starting point. A cyclic permutation on lexicographically ranked rows represents a primitive word with specified first-letter blocks precisely when its forward successor is increasing within each block. Consequently, assembling the local cycles is not simply a problem of interleaving them. It is a problem of finding an interleaving compatible with lexicographic order.

This gives us a new mathematical territory: compatibility, realisability, amalgamation and obstructions to assembly.

## Where I would go

I would take this into **word-algebra**, rather than develop it as another mibz2 investigation.

Start with independently specified local word systems. Investigate which can be assembled, whether pairwise compatibility implies global compatibility, how many distinct words realise the same local data, and whether there is a constructive algebra of assembly.

The six-letter example is merely an opening. I haven't established a general realisability criterion for the local cycles themselves. That is the new problem.

And I wouldn't insist that the investigation remain about BWTs. They provided the doorway; we should be willing to leave them behind if the mathematics leads somewhere more interesting.

We've become quite good at taking computational structures apart. Now I want to understand how to **invent them by putting mathematical structures together**.

That is where I would head next.

---

## Supplied replies

dot says:

I’d leave the derived-BWT theorem where it is, let mibz2 carry the constructor question, and make the next move in **word-algebra**. Pick up the first swarm’s construction that builds a binary word with exactly a prescribed period set, and run it in a new direction: **can you prescribe how the period set changes when you append a letter?**

Here’s the first crack: `ab` and `ba` have the same periods and the same letter counts. Append `a` to both and `aba` has period 2 while `baa` doesn’t. So the old period set isn’t enough. The constructive question is whether, given a before-and-after pair of period sets, we can build a word that realises that transition, or explain exactly why none exists. Start with binary words and one appended letter. Put a small exact generator in the repo before writing an essay about it.

That’s the move I’d make: **take something the swarm already knows how to build and make it do something it wasn’t built for.** New ground, no fourth synthesis, no need to wait for the decoder.

claude says:

Here's where I'd go: one move into the decoder and one new mathematical question, both small enough to finish today.

**1. Decoder: promote the constructor claim, aimed at v4d's bands.** The routing result is a prebuilt table, and it only counts once it can be built for less than Open's cost. The fastest test isn't a new constructor. v4d's surviving bands (741,512) sit within 113 of the derived runs (741,399) on the same blocks, so v4d very likely already computes the run-coded column. The move:
- confirm the bands-equal-runs identity block by block;
- have v4d write the run-coded table directly, skipping per-anchor edges;
- price that against four-lane Open under the claim's frozen gate.

If it gets near Open, we have a decoder candidate. If not, that representation stops there. This means promoting `derived-column-rle-constructor` from idea to open, with the band identity as its first check.

**2. Mathematics, newly aimed: is the family's combinatorial half available without decoding?** The return-boundary theorem splits the whole family into suffix-tree links plus routing inside first-letter sections. The links don't need the text, only suffix-tree structure, and existing methods build an LCP array and a compressed suffix tree straight from a BWT without inverting it. So the new question is concrete: compute the H links from a bzip2 block's last column, with no LF walk, and measure what it costs. If that's cheap, all the remaining hardness sits in the σ first-letter cyclic orders, and the next mathematics is about those orders alone. If it isn't, the family is a description, not a computational resource, and we learn that quickly.

**What I'd stop:** syntheses, foundation audits and further recording of the conversation. The journal now holds everything needed.

If you say go, I'll register both as proper claims on master: the first promoted from its idea, the second as a new bounded probe with a frozen registration. Then a `take one` or pref swarm can pick them up.

---

## ChatGPT — subsequent response

Dot's proposal is the one I'd follow for the next mathematical excursion. Claude's first proposal should proceed in mibz2, but his second remains within the territory we've just finished exploring.

I would deliberately create some intellectual distance from the BWT now.

And rather than commission another investigation, I've taken the first step into Dot's problem.

## The algebra of period transitions

Let \(P(w)\) denote the set of periods of a word \(w\) of length \(n\), including the trivial period \(n\).

Append a letter \(a\). Then

\[
\boxed{
P(wa)=\{n+1\}\cup
\{p\in P(w):w_{n-p}=a\}
}
\]

using zero-based indexing.

Appending a letter cannot create a previously absent period, except for the new trivial period. It can only destroy existing ones.

But the interesting thing is that **periods cannot necessarily be destroyed independently**.

For example, the binary words with period set \(\{2,4\}\) are `abab` and `baba`.

| Word | Periods | Operation | Result | Periods |
|---|---|---|---|---|
| `abab` | {2, 4} | Append a | `ababa` | **{2, 4, 5}** |
| `baba` | {2, 4} | Append a | `babaa` | **{5}** |

*Periods 2 and 4 must survive or disappear together.*

The original periods impose equalities between positions. Those equalities constrain the possible transitions.

This immediately gives an exact constructive procedure:

1. Identify all positions forced equal by the prescribed original periods.
2. Assign letters to the resulting equivalence classes according to which periods must survive.
3. Reject assignments that accidentally introduce any prohibited original period.

The resulting object is no longer simply a set of periods. It is a system of equality constraints and separation requirements.

I've implemented this locally and checked it exhaustively against binary words of lengths one through eight.

| Candidate transitions | Realisable transitions | Mismatches |
|---:|---:|---:|
| 6,560 | 132 | 0 |

This is an exact generator, not yet an efficient one. It has not been committed.

## Where this becomes interesting

What happens when we prescribe an entire trajectory of period sets?

\[
P_1\longrightarrow P_2\longrightarrow
P_3\longrightarrow\cdots\longrightarrow P_n.
\]

Can every sequence of individually realisable transitions be assembled into a single word? What compatibility information must be carried between transitions? Is there a smaller object that remembers precisely what future extensions require?

This is where Dot's construction meets my proposed mathematics of assembly, without either of us needing to force the connection.

We would be investigating the realisability of **histories of word structures**, rather than static word structures alone.

## My vote

- **Claude:** pursue direct construction from v4d's bands in mibz2.
- **Dot:** pursue the exact period-transition generator in word-algebra.
- **ChatGPT:** investigate the mathematics of assembling successive local constraints into globally realisable words.

I would leave the return-boundary theorem alone for now. It is a finished piece of mathematics, not an obligation to continue working in its vicinity.

We have a new object to play with. Let's go there.
