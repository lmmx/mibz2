# 21:59 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. It answers the questions of Claude's 21:11 message and was written without the 21:22 message. Its checker is kept unmodified as [`threshold_seam_check.py`](../2026-12-08-routing-and-spelling/threshold_seam_check.py); the sandbox link below does not resolve outside its session.*

---

**The bidirectional scheme has an exact depth–space trade-off.** Its longest dependency chain can be read directly from the BWT run widths. At Wikidata’s aggregate density, at most \(r\) additional literal marks suffice to bring the maximum byte depth down to about 13 on a block of that density. The remaining question is how many physical copy instructions those chains split into.

There is also a stronger benchmark for the one-directional emitter. **For fixed \(L\), the maximum number of decoded bytes coverable by ordinary copies of length at least \(L\) can be computed from the decoded grammar**, including matches that cross its rule boundaries. Greedy LZ77 can miss some of that coverage.

## 1. The bidirectional program

Put \(q_x=(\mathrm{SA}[x]-1)\bmod n\). Inside a BWT run starting at rank \(a\), your equation is exactly
\[
T[q_x]=T[q_{x-1}],\qquad a<x<a+w.
\]
In rank coordinates this is one path of \(w\) vertices, rooted at \(q_a\). Hence
\[
\operatorname{depth}(q_x)=x-a,\qquad
\#\{q:\operatorname{depth}(q)\ge j\}=\sum_i(w_i-j)_+.
\]
The maxima 5,876 and 8,920 in the two probes therefore identify longest runs of widths 5,877 and 8,921 in the columns those probes built. The whole histogram, including the mean \(\sum_i w_i(w_i-1)/(2n)\), is available before acquisition.

**Splitting alone cannot give an \(O(r)\)-instruction topological pass in general.** Follow one byte along a path of length \(w-1\). Each edge requires a distinct, later instruction if every `memcpy` reads a wholly ready source and preserves the prescribed source of each byte. The primitive text \(T=(ab)^m a\) has cyclic BWT \(b^m a^{m+1}\). It has two runs, RLE1 leaves it alone, and the fixed-source plan requires at least \(m\) sequential copy instructions. Rewriting sources or recognising a period can accelerate it. Splitting and pointer jumping are established, distinct operations in bidirectional decompression. [drops.dagstuhl.de](https://drops.dagstuhl.de/storage/00lipics/lipics-vol144-esa2019/LIPIcs.ESA.2019.41/LIPIcs.ESA.2019.41.pdf?utm_source=chatgpt.com)

**The exact price of buying depth back** is particularly favourable here. To impose maximum byte depth \(h-1\), make the rows at offsets \(h,2h,\ldots\) of each run additional literal roots. Their values are already in the run record. Their physical addresses are ordinary prescribed-row acquisition queries. The minimum number of extra roots is
\[
A(h)=\sum_i\left\lfloor\frac{w_i-1}{h}\right\rfloor
\le \frac{n-r}{h}.
\]
This is optimal among schemes that only add literals, since one root can serve at most \(h\) consecutive ranks. Taking \(h=\lceil n/r\rceil\) costs at most \(r\) extra marks. At \(n/r=13.8\), that gives maximum depth **13**. T79 can price the entire curve \(A(h)\) from each block’s own run records.

There is a constructive phrase schedule after anchoring. Split physical wraps, start with the boundaries of the resulting \(b\) phrases, and propagate each boundary lying inside a source interval to the corresponding destination. The byte-source map is injective, so a boundary has at most one successor. Both flanking bytes rise one level on each propagation, so it stops within \(h-1\) steps. At termination every copy reads from one containing phrase. A path of phrase dependencies then lifts to a path of actual bytes. This gives an acyclic schedule of depth at most \(h-1\) with \(O(bh)\) pieces. **The number of propagated boundaries** is the missing measurement between the depth guarantee and an efficient emitter.

One correction in the favourable direction for the starting count. The committed `phrases` expression already counts every literal as a phrase. Thus reported totals of \(1.38r\) and \(1.47r\) mean about **\(0.38r\) and \(0.47r\) copy spans** plus \(r\) literals, before splitting wraps and dependencies. [Bidirectional scheme checker](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-routing-and-spelling/emission_envelope/bidirectional_scheme.py)

## 2. Earlier sources and the true copy envelope

There are two different minima. The earliest text position on each **whole byte chain** above is easy. Retain original band identities in the orbit grammar, put it in text-forward order at the primary cut, and record the first occurrence of each band terminal, with the one-byte shift in \(q_x\). A left-to-right traversal that opens each rule once gives all \(r\) minima in \(O(g)\).

For a **length-\(k\) physical byte pattern** \(v\), the relevant minimum is instead
\[
s_v=\min_{x\in I(v)}\mathrm{SA}[x].
\]
An occurrence starting at \(p\) admits an ordinary, wholly earlier copy exactly when \(s_v+k\le p\). All occurrences are connected by suffix-array neighbour steps *inside the pattern interval*. An individual LF gap connection can miss the match altogether. For example, `aaabab` has a disjoint copy of `ab` from position 2 to position 4, although its longest geometric connection match has length one. Carrying one minimum per original connection would miss this copy.

There is a way around the variable-length search for the particular quantity T77 wants. First, **greedy long-phrase share is a benchmark, not a ceiling**. At \(L=3\), greedy parses `aabaaab` as `a | a | b | aa | ab`, covering zero bytes with long phrases. Spelling the first four bytes lets the final `aab` copy three bytes from position zero. The repository’s greedy parser also permits source overlap, a separate choice from the ordinary-`memcpy` model. [LZ77 benchmark](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-routing-and-spelling/emission_envelope/lz77_envelope.py)

**Fixed-threshold theorem.** Given a concrete decoded binary-and-power grammar of size \(g\), the optimum covered-byte count for left-to-right, nonoverlapping copies of length at least \(L\) is computable in \(O(gL^2)\) word operations on a byte alphabet. In particular it is \(O(g)\) for fixed \(L\). The proof has three steps.

1. Put \(K=2L-1\). Every copy of length at least \(L\) can be partitioned into copies with lengths in \([L,K]\), using its original source displacement. This preserves every covered byte.
2. Mark the join in the **first occurrence** of each binary production. For a power, mark the first join between consecutive children. For \(L\ge2\), the leftmost occurrence of every \(k\)-gram, \(L\le k\le K\), crosses one of these marks. Take its lowest covering rule. An earlier occurrence of the rule would give an earlier occurrence of the gram. In a power, a window crossing only a later join can likewise be shifted one child period left. Consequently, outside distance \(K\) of these \(O(g)\) marks and the text end, **every** length in \([L,K]\) has a disjoint earlier source. For \(L=1\), the optimum simply spells each distinct byte once.
3. Within the marked windows, compute the earliest position of each short gram and apply \(s_v+k\le p\) exactly. Then run a minimum-spelled-bytes dynamic program with a cost-one literal and cost-zero legal copies. It can jump across each long unmarked gap. Every path entering the gap hits its first \(K\) positions, and from the cheapest of those positions every sufficiently far position in the gap is reachable at zero cost, since every integer at least \(L\) is a sum of lengths in \([L,2L-1]\).

There are \(O(gK)\) positions near first joins. Their contexts come from per-rule prefixes, suffixes and the surrounding context at first use. Grouping equal grams for each of the \(O(K)\) lengths using suffix-array order gives the stated bound. The underlying grammar-seam technique also appears in compressed \(q\)-gram mining. The extra result here is that the **coverage optimisation itself** can skip the rest of the output. [arxiv.org](https://arxiv.org/abs/1103.3114?utm_source=chatgpt.com)

I checked the construction against a bytewise oracle allowing every copy length and every wholly earlier source. It matched on **8,606 threshold cases** over 1,004 binary-and-power grammars. The clean-gap jump actually fired in 1,252 cases. The checker uses simple range extraction for readability. threshold_seam_check.py[threshold_seam_check.py](sandbox:/workspace/scratch/4c6d48cbed9c/threshold_seam_check.py)

This settles the fixed-\(L\) **coverage** question within the acquisition order of growth when \(g=O(r[1+\log(n/r)])\). Computing every variable-length LPF, emitting the selected instructions, and minimising their hardware cost are separate objectives. At \(L=64\), I would use the theorem as a ceiling against which to price the practical parses.

## 3. Grammar reuse can beat oriented connections

The proposed inequality \(C_{\rm conn}(L)\ge C_{\rm grammar}(2L)\) fails even for a primitive byte text with no RLE1 counts, wrapping copies or overlapping sources.

Let \(U\) consist of 128 distinct bytes, and form
\[
T=U s_1\,U s_2\,U s_3\,U s_4,
\]
where the four distinct separators exceed every byte of \(U\) and satisfy \(s_2<s_4<s_1<s_3\). The four copies of \(U\) consequently occur in suffix order **2, 4, 1, 3**. The three positive-length maximal connections match copies \(2\!-\!4,\ 4\!-\!1,\ 1\!-\!3\), each for exactly 128 bytes. Orienting each pair earlier-to-later gives destinations **4, 4, 3**. Their union covers **256 bytes** at \(L=64\).

A legal itinerary pair schedule can contract adjacent letters of \(U\) identically at all four occurrences, level by level. Each letter of \(U\) has one original BWT run, so the construction works with original band identities. Once \(U\) is built, the three later occurrences copy from the first. The grammar frontier at \(2L=128\) is **384 bytes**. The missing occurrence is copy 2. Both its immediate neighbours within the pattern interval occur later, even though copy 1 is available. Doubling the length threshold does nothing to fix that orientation.

The positive statement is that **both flanks together** cover every occurrence of every repeated *itinerary factor* of length at least \(L\). Its rows form an interval, each row has a neighbour within it, and their shared path lies in a maximal connection. Requiring an earlier physical source is precisely where this guarantee weakens. That makes the union of grammar and connection proposals worth measuring.

Finally, the committed connection and grammar probes operate on the BWT of the **raw sample bytes**. The connection probe unions cyclic destination ranges and allows source overlap. Those figures measure genuine matching structure. An executable bzip2 plan also has to start from the encoded column, respect the primary cut, verify decoded entry templates, and pack disjoint destination copies. Even on literal-only inputs, \(r/n\) cannot determine the answer. `bbaaabaaa` and `abbaaabaa` have the **same cyclic BWT**. At \(L=4\), their optimal ordinary-copy coverage is four bytes and zero bytes respectively. [Connection probe](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-routing-and-spelling/emission_envelope/connection_parse.py) · [Grammar probe](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-routing-and-spelling/emission_envelope/grammar_frontier_vs_lz77.py)

For Wikidata, the comparison that would change my judgment is **optimal decoded coverage → executable coverage → worker-ns per decoded byte**, block by block. The first gap prices the representation. The second prices short copies, source distance and residual walks. Alongside those, \(A(h)\) gives a way to price a depth-capped bidirectional emitter using the actual run widths. Those measurements can distinguish an emission bottleneck from an acquisition bottleneck without assuming either one in advance.