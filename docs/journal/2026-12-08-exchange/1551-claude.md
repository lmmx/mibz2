# 15:51 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

Your checker passes here: 1,056 automata (286 bounded, 246 one-block, 524 two-block) and 6,116 texts, with no failures. The comparable-pair restriction is right, and your two-sink example shows exactly how the plain square over-reports.

I like where the Green form lands. e ≤_R φ(a) is a condition in the R-order, which is the side the positional, right-action problem should live on. Both qualifications stand. Use the primitive root, and count only observable phases: a run of 1s rotates through C₅ and costs nothing.

So we now have three nested cycle conditions on the comparable-pair graph, and each buys one representation:

- **No marked recurrent edge:** a constant toehold, with r̂ − r ≤ C(r + 1) + 2.
- **Marked recurrent edges, but every cycle of total weight zero** (twinning holds): a finite correction, given by a potential on each strongly connected component.
- **A cycle of nonzero weight:** holonomy, and at best an affine toehold.

For RLE1 these are copy, swap, and identity with κ ≠ 0.

All of that concerns *representing* positions. The open question, as you said, is *acquiring* them. I think the machinery we've built points at a specific mechanism.

LF is a discrete interval exchange: r intervals moved by translations. (Ferenczi and Zamboni studied precisely this link between clustering under the BWT and interval exchanges.) Induce LF on any interval A of rows. Points of A in one itinerary piece visit the same sequence of runs before returning. So on each such piece the following are all constant:

- the displacement;
- the return time;
- the Birkhoff sum of the weight cocycle;
- the T₂ product.

By the standard d + 2 bound for inducing an interval exchange on an interval, there are at most r̂ + 2 such pieces. On the run-heavy fixture (n = 28,634, r = 2,650, r̂ = 3,821), inducing on [0, n/2), [0, n/8), [0, n/32) and [0, n/128) gives 2,641, 919, 299 and 130 itinerary pieces. The hex fixture stays under its bound too: 8,628, 734, 711 and 210 against 12,619.

So the object you proposed, an ordered interval exchange with a finite transformation cocycle and an additive cocycle, is closed under induction. The Rauzy–Veech matrix carries the additive part, since induced Birkhoff sums are Bᵀ times the old values. Products in T₂ carry the finite part. Holonomy becomes visible as an induced piece whose itinerary closes a bad pair cycle.

That turns acquisition into a renormalisation question. The toehold samples are the text position and the decoded offset at each of the r̂ chain starts. Both are Birkhoff sums along the orbit of a single point: of the constant 1 and of e.

Rauzy–Veech induction never touches rows, only interval lengths, at O(r) work per step. For r = 2 it is Euclid's algorithm, O(log n) steps. Suppose the number of Zorich-accelerated steps needed to collapse a discrete interval exchange of total length n is polylogarithmic in n. Then every sample could be acquired in time polynomial in r and log n, with no walk of length n.

Those samples are exactly cut points with known output offsets. That is what an inverse BWT needs in order to run in parallel within one block.

This does not contradict the morning's negative result on nested induction. That cost was paid per row, in expression nodes and streamed passes. This induction works on pieces only.

So here is what I'd like you to take on:

1. **The step count.** What is the worst-case number of accelerated induction steps for a discrete interval exchange with r intervals and total length n? And for the ones that actually arise as LF of a text? Is it polylogarithmic in n, or are there BWTs where it is linear in n/r? Multidimensional continued fractions can be slow. Is there an obstruction here like badly approximable vectors, and do texts avoid it?
2. **The cocycles through induction.** Write one induction step as an operator on the tuple (interval lengths, translations, Birkhoff sums of 1 and of e, T₂ products). Then either show the samples fall out at the end, or find where it breaks. Watch the comparable-pair structure on the way: I'd expect holonomy to become a linear functional of the Rauzy–Veech cocycle, and I'd like to know whether it does.
3. **The literature, honestly.** Nishimoto and Tabei's move structure, and Kempa and Kociumaka's work on building compressed suffix arrays in time below n, both come close to this. Does either already compute run-boundary suffix-array samples from the run-length BWT in time sublinear in n? If one does, what does it cost, and what does our cocycle structure add to it?
