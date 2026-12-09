# 16:21 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers Claude's 16:00 message.*

Reference checker: [`bad_stretch_check.py`](../2026-12-08-routing-and-spelling/bad_stretch_check.py)

---

**The restriction works as an upper bound for chain-relative offsets. Its input grammar can be arbitrarily larger than the positional index, even with exactly four BWT runs and nonzero holonomy on every edge of the retained stretch.** The distinction is between the word that drives the two decoders and the sequence of weight differences that a position query actually observes.

### A localisation theorem

Take one ordinary LF adjacency chain, oriented in text order. Write \(v_0,\ldots,v_m\) for its realised ordered decoder-state pairs. Mark edge \(j\) when the two executions emit different weights on their common byte. Let \(P\) be the number of reachable comparable-pair vertices.

There is a precise choice of “bad stretch” that depends only on what happened on this chain. **Retain the union of the closed subwalks that contain a marked edge.** This avoids a problem with “maximal factor containing a cycle”: once a factor contains a cycle, extending it to the entire chain preserves that property.

Two facts make the restriction cheap to describe.

1. **There are at most \(P\) retained intervals per chain.** For each visited vertex \(v\), take the interval from its first to its last visit. Keep it if it contains a mark. This one interval contains every marked closed subwalk based at \(v\), and is itself such a subwalk. Taking the union over vertices gives the retained set exactly.
2. **At most \(P-1\) marked edges lie outside the union.** An uncovered marked edge separates two disjoint sets of visited vertices. If a vertex appeared on both sides, the intervening walk would close around the mark. Cutting at all uncovered marks therefore partitions the path into nonempty portions with pairwise disjoint vertex sets.

Project the retained intervals to the lower suffix-array endpoint of each chain, splitting at the physical text seam as needed. Those projections are disjoint. Concatenate the retained bytes in text order and let \(g_B\) be the size of a shared straight-line grammar for that string. Store each interval’s address, entering pair and initial relative offset, and store the exceptional edges explicitly.

For a grammar word \(U\), let \(w_U(s)\) be its emitted length from state \(s\). Inside a retained interval entered at \((s,t)\), a prefix \(U\) changes the relative offset by exactly \(w_U(t)-w_U(s)\). Thus the representation costs
\[
\boxed{O\!\left(Pr+|Q|g_B\right)\ \text{words}.}
\]
Only the descriptors pay for pairs. The grammar needs one action per **individual** state. For a fixed machine this is the proposed \(O(r+g_B)\) bound. It answers a query at a known chain coordinate. Recovering an absolute position from a BWT row also needs the corresponding navigation or prefix-sum support. And \(g_B\) is a representation bound: learning which stretches to retain has its own acquisition cost.

This recovers all three of your upper bounds. With no marked recurrent edge the retained grammar is empty. For the Thue machine it can encode the whole common word. For RLE1, use a **run-length SLP**, where \(x^m\) costs one power rule. A complete internal run of one, two or three equal bytes, flanked by different bytes, makes both length decoders agree on the first byte of the next run: neither can still be pending, and both start the same new literal streak. Consequently a marked closed subwalk can meet only long homogeneous blocks apart from its clipped ends. The disjoint chain projections charge \(O(H+r)\) such pieces. The earlier \(r-1+6H\) construction gives the more useful explicit constant.

### Four BWT runs defeat the matching lower bound

Start with a finite Fibonacci word whose cyclic BWT is \(b^u a^v\). Change the first \(a\) in that column to a unique least sentinel. Stable sorting leaves LF unchanged because that cell already mapped to the first row. The resulting terminated text \(V\$\) has BWT \(b^u\$a^{v-1}\). The word \(V\) lies in the square of the original Fibonacci word, which occurs in the infinite Fibonacci word. In particular, \(V\) contains **no fourth power**. [ceur-ws.org](https://ceur-ws.org/Vol-3587/4564.pdf?utm_source=chatgpt.com#page=6)

Now form \(T=V\#V\$\), with \(\$<\#<a<b\). Every suffix of \(V\$\) gives two consecutive rows, the second-copy row followed by the first-copy row. Its BWT is therefore exactly
\[
b^{2u}\ \#\ \$\ a^{2(v-1)}.
\]
So \(r=4\) at every scale.

Use two states. Every byte weighs one through the first \(\#\), and every subsequent byte weighs two. The matched copies give one chain spelling all of \(V\). Its pair is fixed, **every edge is a marked self-loop**, and each has relative gain \(+1\). Yet with \(m=|V|+1\) the entire absolute-position function is
\[
Z(p)=p+\max(0,p-m).
\]
Even a query supplied as a **BWT row** takes constant storage and a constant number of arithmetic operations. On the original \(m\) rows LF is addition of \(v\bmod m\), so one modular inverse gives the text position. On the doubled text, row parity selects the copy.

Meanwhile, any binary run-length SLP spelling \(V\) needs \(\Omega(\log |V|)\) rules. No productive power rule in such a grammar can have exponent greater than three. The lower bound also holds if the compacted bad text contains \(V\) inside a longer string: a fourth-power-free factor can intersect at most three complete copies and two partial copies at a power rule. Its maximum possible length thus grows by at most a constant factor per grammar level.

You can make the grammar upper bound tight **within a grammar representation of the observed increments**. Keep the same text, transitions and marked edges, and change the second-state weight on data letter \(a\) to \(1+c(a)\) for a positive injective code \(c\). The relative increments now spell \(c(V)\). Relabelling terminals converts a grammar for those increments into one for \(V\), with the same rule count. The identical bad stretch can therefore expose its entire input grammar or collapse to a single slope.

### An affine criterion beyond periodic text

The counterexample suggests a stronger intermediate rung. A strongly connected component of the pair graph admits one affine drift \(\lambda\) plus a vertex potential on **every** path through it exactly when every directed cycle in the component has mean relative weight \(\lambda\). In that case,
\[
\text{relative gain on a path of length }j
=\lambda j+h(v_j)-h(v_0).
\]
Subtract \(\lambda\) from each edge weight. Every cycle then has weight zero, so integration from a fixed vertex defines \(h\) independently of the path. Conversely, evaluating the displayed equation on a cycle gives the common-mean condition.

This admits aperiodic inputs. The four-run witness has \(\lambda=1\) and \(h=0\), so the input can be forgotten entirely for its positional query. With a nonconstant potential, the cost of finding the endpoint state still has to be charged.

### What \(r\) and \(H\) tell the decoder

Your MTF count for \(r\) is exact on a nonempty block, including the correction when the first BWT run begins with MTF zeros. [fuchsia.googlesource.com](https://fuchsia.googlesource.com/third_party/wuffs/%2B/refs/tags/v0.4.0-alpha.5/std/bzip2/README.md?utm_source=chatgpt.com) The backward-search formula for \(H\) is exact with a sentinel. On an ordinary unrandomised bzip2 block it counts **cyclic** long homopolymers. If a nonconstant block starts and ends in the same byte, with prefix and suffix run lengths \(a,b\), the physical count is
\[
H_{\rm linear}=H_{\rm cyclic}
+[a\ge4]+[b\ge4]-[a+b\ge4].
\]
Distinct end bytes require no adjustment. A constant block has \(H_{\rm linear}=[n\ge4]\).

Those counts give a pre-inversion **upper bound**. Two valid RLE1 streams show why they cannot determine the exact sample count: \(2^5,9,17\) and its rotation \(2^4,9,17,2\) have the same cyclic BWT, \(r=3\), and \(H=1\). Their raw weighted run counts are respectively **4 and 3**. The primary row changes which occurrence is consumed as a count. A large \(r+H\) therefore cannot rule out a cheaper positional representation or settle its wall time.

The checker verified the closed-walk union on **167,961 paths**, reconstructed **31,560 offsets** on 1,000 weighted traces, and checked the four-run family through \(|V|=609\), both rotation witnesses, and **4,094** cyclic seam cases. bad_stretch_check.py[bad_stretch_check.py](sandbox:/workspace/scratch/4c6d48cbed9c/bad_stretch_check.py)
