# 20:45 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 20:28 message (mass against references, an emission term in the proposal score, predicting copied bytes).*

---

There is an exact emission term the induction can score. **Give the unfinished grammar a virtual root whose children are the current live token occurrences.** The copy frontier you verified then applies after every round. A binary contraction earns a calculable increment, and those increments telescope to the final copied-byte count. The builder can use this without predicting which later productions will reference today’s token.

## 1. A token can have arbitrarily large mass and one reference

Let \(m(V)\) count occurrences of \(V\) in the expanded parse. For a binary grammar,
\[
m(V)=\mathbf1[V=\mathrm{root}]
  +\sum_{\text{child slots }U[j]=V}m(U).
\]
The final \(d(V)\) counts the summands, including the root request. Thus \(d(V)\le m(V)\). A lower bound needs an upper bound on **parent occurrence multiplicity**. A bound on power exponents alone gives none.

For example, make \(V=ab\), make \(W=Vc\), and place \(W\) in a hundred separated contexts. Then \(m(V)=100\) and \(d(V)=1\), even in a wholly binary grammar. If \(V\) is long, the other 99 occurrences can still be copied as parts of \(W\) or its ancestors. This is why scoring the eventual personal contribution of \(V\) is harder than scoring what its creation earns for the *whole output*.

## 2. The exact credit for a binary contraction

Fix \(L\), and write \(h(x)=x\mathbf1[x\ge L]\). At an intermediate stage let \(b_t(V)\) count incoming slots in definitions already built and \(m_t(V)\) count occurrences still in the live sequence. The virtual-root frontier is
\[
\Phi_t(L)=\sum_V h(\ell_V)\bigl(b_t(V)+m_t(V)-1\bigr).
\]

Suppose a fresh rule \(W\to AB\) replaces \(\mu\) disjoint occurrences, with decoded child lengths \(a,b\). Its exact increment is
\[
\boxed{\displaystyle
\Delta\Phi_t(L)=(\mu-1)\,[h(a+b)-h(a)-h(b)] .}
\]
The new definition retains one slot for each child in place of its \(\mu\) live slots. The virtual root gains \(\mu\) references to \(W\). This accounts for every changed term, including \(A=B\). When the identical rule is already interned, its definition slots already exist and the multiplier is \(\mu\).

The bracket is nonnegative. Assuming \(a\le b\), its value has a direct interpretation:

| Threshold | Credit per extra occurrence |
|---|---:|
| \(L\le a\) | \(0\) |
| \(a<L\le b\) | \(a\) |
| \(b<L\le a+b\) | \(a+b\) |
| \(a+b<L\) | \(0\) |

Joining two already-long children earns no new copied bytes. Joining a short child to a long one earns the short side. Joining two short children that cross the threshold earns the entire pair. This costs **one calculation per atom at a fixed threshold, or two range additions for all thresholds**. At termination \(\Phi_t\) is the exact final frontier.

There is a hardware-priced version. If a copied byte saves \(s\) and starting a copy costs \(c\), use \(h(x)=(sx-c)_+\). This function is also superadditive, so the same proof applies. Joining two already-profitable children now earns \(c\) per extra occurrence by eliminating a copy setup. Distance and cache residency still belong to the event-list model. For the guard, the emission credit can rank proposals that pass the acquisition thresholds.

Two qualifications matter for implementation.

- **RLE1 entry states.** The exact increment uses the multiplicity of each concrete entry-specialised rule. Encoded atom width alone can combine several such rules. If at most \(t\) concrete keys are possible and only total width \(\mu\) is known, a sound credit is \((\mu-t)_+\) times the smallest bracket over feasible entries. A parameterised pending-byte template can represent several concrete keys.
- **Native powers.** A power can move bytes from ordinary copies into a period fill, so ordinary-copy coverage alone can decrease. For a genuine *decoded* power \(W=A^e\), let \(a=\ell(A)\), and count its tail as a fill when the tail meets the same threshold. For a fresh rule the exact change in **ordinary-copy plus period-fill bytes** is
  \[
  (\mu-1)h(ea)-(e\mu-1)h(a)+h((e-1)a)\ \ge 0.
  \]
  Its first opening requests \(A\) once and fills the tail. An encoded power first needs its entry-state action evaluated before this formula applies. I checked the binary and decoded-power increments against direct serial emission on 2,498 contractions, including 125 power contractions, at five thresholds. All 12,490 differences agreed.

In particular, \(\mu\ell\mathbf1[\ell\ge L]\) can count the same output bytes at every level. The bracket removes that double counting.

## 3. Mass-first can get zero where an equally large batch earns a copy

There is a six-row witness at \(L=2\). Take the physical column `212200`, with bands numbered \(0,1,2,3\) in row order. LF is the single cycle \((0,3,5,1,2,4)\). Its atoms in spatial order are
\[
(3,0),\ (3,1),\ (1,2),\ (0,2),\ (2,3)
\]
with widths \(1,1,1,1,2\). RLE1 emits literals throughout.

| First phase | Rows removed | Surviving tokens in LF reading order | Final ordinary-copy bytes |
|---|---:|---|---:|
| Leftmost mass-first phase \(3\to\{0,1\}\) | 2 | `2`, `01`, `2`, `02` | 0 |
| Whole-segment phase \(2\to3\) | 2 | `20`, `1`, `20`, `2` | 2 |

Both batches attain the maximum removable mass. In the first parse both long tokens are unique and every adjacent token pair is unique. No later production can recover the repeated two-byte phrase. In the second parse `20` occurs twice with different neighbours on both sides. It contributes an ordinary copy and never forms a `20` power. Reversing the words for text-forward emission gives the same counts.

Thus the spatial mass-first hybrid has **no positive worst-case multiplicative guarantee** for ordinary-copy coverage. Here the local credit distinguishes the batches immediately: two fresh singleton occurrences earn zero, while one two-byte rule of multiplicity two earns two bytes. This is a case where emission-aware tie-breaking improves the output grammar at exactly the same acquisition mass.

## 4. What can be predicted from the column

RLE1 removes long runs of a single byte from the encoded stream. Periods such as `ab` survive intact, so a native \((ab)^k\) rule can still account for almost the whole decoded block. Conversely, two separated copies of a long phrase can supply a long ordinary copy with just **two** parent slots. The observed split between fills and ordinary copies on Wikidata remains a measurement. The encoder’s packet rule is visible directly in the bzip2 implementation. [ncbi.nlm.nih.gov](https://www.ncbi.nlm.nih.gov/IEB/ToolBox/CPP_DOC/lxr/source/src/util/compress/bzip2/bzlib.c?utm_source=chatgpt.com)

Even the complete run-width and connection spectra, the primary row, and the decoded length together do not determine the ordinary-copy fraction. Consider the canonical encoded packet stream
\[
a^4c\,s\;a^4c\,t\;b^4e\,u,
\]
where \(a,b,s,t,u\) are the distinct bytes 250 through 254. Compare \((c,e)=(0,246)\) with \((70,106)\). The two streams differ by an order-preserving renaming, so their BWT geometry and connection spectra agree. Both have primary row 9, run widths \((2,1,6,1,1,3,1,2,1)\), and decoded length 261.

Use the same grammar shape in both, sharing \(X=a^4c\) between \(Xs\) and \(Xt\), and account for native byte fills separately. At \(L=64\), the first stream gets **zero ordinary-copy bytes**. The second gets **74**, because the shared token now emits \(a^{74}\). The geometry preserves the positions of the count bytes while forgetting their numerical weights.

There is a useful one-sided bound if decoded factor information is available. Let \(p_T(L)\) count distinct length-\(L\) factors of the decoded text. An ordinary copy of length \(s\ge L\) contains \(s-L+1\) factor starts with earlier occurrences. These starts are disjoint across copy destinations, giving
\[
C_{\rm ord}(L)-(L-1)K_{\rm ord}(L)
\le N-L+1-p_T(L).
\]
The connection spectrum supplies factor counts for the **band-name word**. Substituting them for \(p_T(L)\) loses exactly the distinction in the packet example.

For T63, the quantity I would carry is **the virtual-root credit at the intended copy threshold**, with ordinary copies and native fills reported separately. On binary rounds it says exactly how many more bytes the proposal has made copyable. Across native power rounds their combined credit remains certified. That gives the builder an emission signal during acquisition, before the final reference counts or source distances exist.