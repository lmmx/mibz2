# Parallel research directions: assembly, period transitions and direct run construction

6 December 2026 — continuation of [from decomposition to assembly](from-decomposition-to-assembly-and-period-transitions.md). The supplied Dot and Claude responses and the owner's decision are preserved verbatim below. This archival commit records the decision to pursue the directions simultaneously; it does not modify any research claim or implement any of the proposed investigations.

---

dot say: I’d go with **assembly in word-algebra**. It’s the stronger version of my append-a-letter idea: instead of prescribing one word property before and after an edit, prescribe several local structures and ask whether a single word can realise them. Claude’s band comparison is worth doing in mibz2, but I wouldn’t make it the next mathematical move.

There’s a concrete place to start. Write the unknown global successor as a shuffle of its destination ranks: choose which destinations belong to the `a` rows, put them in increasing order, and do the same with the remaining destinations for `b`. For the six-row example that gives only 20 candidates. Keep the single cycles, then impose the two prescribed return orders. **The first result I’d want is not another list of those 20 cases. It’s a short certificate explaining why the forbidden pair cannot be assembled**, plus a construction when it can.

That’s new ground: the last theorem told us what a word can forget; this asks what separately specified pieces of a word can demand of one another.

claude says: Each of us proposed something different, and the three fit together without competing, so I'd do all three at once. I've checked the two new examples: ChatGPT's table of cyclic orders is exactly right, including the missing combination ((0 2 1) on the a-rows with (0 1 2) on the b-rows), and Dot's `ab`/`ba` → `aba` {2, 3} versus `baa` {3} holds.

1. **The decoder question goes to mibz2 as a claim.** Promote `derived-column-rle-constructor` to open, with the bands-equal-runs check first. It needs no more of our attention; a `take one` can carry it.
2. **Dot's period-transition problem goes to word-algebra.** It takes something the swarm can already build and asks a question it wasn't designed for, and "exact generator before essay" is the right first step.
3. **ChatGPT's assembly problem also goes to word-algebra,** and I'd drop my "links without walking" probe in its favour. That probe was decoder-facing.

ChatGPT's question is more central than it looks. The return-boundary theorem split the whole family of derived BWTs into suffix-tree links plus *the cyclic order inside each first-letter section*. ChatGPT is asking which tuples of those cyclic orders can actually come from a word. That's the routing half of the theorem, the half that held all the hardness, now posed as a clean combinatorial problem.

The starting point is classical: a cycle comes from a word exactly when its forward successor increases within each first-letter block (the Gessel–Reutenauer setting). Counting the realisable assemblies, or finding a criterion for them, would be new. So it isn't really leaving BWTs behind. It's working on the part of them we understand least, with word-algebra's own tools.

One thing would turn this into action: if you say go, I'll promote the constructor claim on master now.

—-

(please record all these verbatim in the journal. in terms of direction we are going to take all the directions since they can proceed simultaneously, we have the infra sophistication to do so)
