# Synthesis — standardisation and first-return induction

The following conversation response is archived verbatim.

---

## 1. Stable standardisation

Let \(L=L_0\cdots L_{n-1}\) be a column over a totally ordered alphabet. Its standard permutation is

\[
P(i)=\operatorname{std}(L)(i)
    =C[L_i]+\#\{j<i:L_j=L_i\},
\]

where \(C[a]\) counts the letters strictly smaller than \(a\). This is LF.

Put \(F=\operatorname{sort}(L)\) and \(T=P^{-1}\). Then

\[
F_i=L_{T(i)},
\]

so the forward word at row \(i\) is

\[
F_iF_{T(i)}F_{T^2(i)}\cdots.
\]

The Gessel–Reutenauer correspondence identifies an arbitrary column with a multiset of primitive necklaces: one necklace for each cycle of \(T\). Its inverse is the extended BWT, obtained by sorting the rotations of those necklaces by their infinite periodic continuations and reading the last column. Ordinary cyclic BWT is the corresponding special case. A primitive source word gives one cycle; a power \(u^q\) gives \(q\) copies of the primitive cycle associated with \(u\). The primary index supplies the phase. ([reutenauer.math.uqam.ca](https://reutenauer.math.uqam.ca/wp-content/uploads/2024/05/Alternating-lexico.pdf?utm_source=chatgpt.com), [iris.unipa.it](https://iris.unipa.it/handle/10447/26745?utm_source=chatgpt.com))

Thus inversion starts with a stable permutation carrying an ordered output. There need not be a single cycle, and the requested output length need not be the length of the marked cycle.

Two identities expose the structure available before any induction.

### Local sorting followed by stable merging

Split the column into contiguous blocks,

\[
L=W_0W_1\cdots W_{m-1},
\]

and define

\[
L_0=\operatorname{sort}(W_0)\cdots\operatorname{sort}(W_{m-1}),
\qquad
\tau=\bigoplus_j\operatorname{std}(W_j).
\]

Then

\[
\boxed{\operatorname{std}(L)=\operatorname{std}(L_0)\circ\tau.}
\]

Indeed, the \(r\)-th occurrence of \(a\) in block \(j\) has global stable rank

\[
C[a]+\sum_{h<j}|W_h|_a+r
\]

on both sides.

Equal Parikh vectors—the condition underlying abelian repetitions—replace the prefix sum by \(j|W_0|_a\). They simplify the merge. They impose no comparable restriction on \(\tau\): choosing each binary block independently from \(01\) and \(10\) leaves one independent bit per block. This is an exact factorisation, with no compression conclusion attached.

### Fixed-length output blocks standardise to powers

Define

\[
V_k(i)=L_{P^{k-1}(i)}\cdots L_{P(i)}L_i.
\]

Regard these length-\(k\) words as letters of a lexicographically ordered alphabet. Then

\[
\boxed{P^k=\operatorname{std}\bigl(V_k(0),\ldots,V_k(n-1)\bigr).}
\]

For the induction step, comparing \(P^{k+1}(i)\) and \(P^{k+1}(j)\) first compares \(L_{P^k(i)}\), then \(P^k(i)\) and \(P^k(j)\). By induction, the latter comparison is the stable comparison of \(V_k(i)\) and \(V_k(j)\). That is precisely the stable comparison of the new length-\((k+1)\) keys.

This is the algebra behind a superalphabet or \(k\)-step inversion. It also locates its acquisition problem: constructing every \(V_k(i)\) by following \(k\) links per row performs the dependent reads that the resulting table is meant to save.

## 2. The operation is first-return state elimination

A deterministic word-output machine consists of a state permutation \(f:X\to X\), an output function \(u:X\to\Sigma^*\), and a positive original-step count \(a:X\to\mathbb N_{>0}\).

Two such transitions compose as

\[
(f,u,a)\star(g,v,b)
=
\bigl(g\circ f,\;
      u\cdot(v\circ f),\;
      a+b\circ f\bigr).
\]

The output multiplication is ordered concatenation. The state acts on output functions by substitution. This is the usual semidirect-product construction underlying transformation wreath products and sequential machines. Its associativity follows from substitution and associativity of concatenation. ([combinatorics.org](https://www.combinatorics.org/ojs/index.php/eljc/article/download/v17i1r164/pdf/?utm_source=chatgpt.com))

For a nonempty section \(A\subseteq X\), define

\[
h_A(x)=\min\{j>0:f^j(x)\in A\},
\qquad x\in A.
\]

The induced machine has transition, output and clock

\[
R_A(x)=f^{h_A(x)}(x),
\]

\[
U_A(x)=u(x)u(fx)\cdots u(f^{h_A(x)-1}x),
\]

\[
a_A(x)=\sum_{j=0}^{h_A(x)-1}a(f^j x).
\]

A coordinate map \(\chi:Y\to A\) turns this into a renormalisation:

\[
\mathcal R_{A,\chi}(f,u,a)
=
\bigl(\chi^{-1}R_A\chi,\;U_A\chi,\;a_A\chi\bigr).
\]

The section, its coordinates and their construction costs are part of the operation.

There is an equivalent state-elimination formula. Use the semiring of languages of pairs \((w,t)\), with union as addition and

\[
(w,t)(v,s)=(wv,t+s)
\]

as multiplication. Let \(M\) be the weighted transition matrix, and write \(B=X\setminus A\). The matrix of positive first returns is

\[
\boxed{
K_A=M_{AA}+M_{AB}M_{BB}^{*}M_{BA}.
}
\]

Every first-return path is either a direct edge inside \(A\), or an edge into \(B\), a path wholly inside \(B\), and an edge back to \(A\). These alternatives account for the formula. On cycles meeting \(A\), the internal paths are finite; cycles wholly inside \(B\) cannot be entered from \(A\). This is classical Kleene state elimination for weighted automata. It specifies the answer without specifying an economical way to compute the star. ([kurims.kyoto-u.ac.jp](https://www.kurims.kyoto-u.ac.jp/EMIS/journals/DMTCS/pdfpapers/dm070105.pdf?utm_source=chatgpt.com#page=1))

For nested sections \(B\subseteq A\),

\[
\boxed{\mathcal R_B(\mathcal R_A(f))=\mathcal R_B(f)}
\]

with the same ordered output and original-step count. The \(R_A\)-orbit lists precisely the successive encounters of the original orbit with \(A\). Its first subsequent encounter with \(B\) is therefore the original orbit’s first subsequent encounter with \(B\). The concatenations concatenate, and the clocks add.

**Rauzy–Veech is first-return state elimination in a representation where order controls the refinement.** A useful extension must retain that operation and supply another reason why its refinement and output construction stay cheap.

The word representation matters here. A cut inside a shared word is an occurrence, not merely a grammar node. The species identity

\[
\mathcal L'\cong\mathcal L\cdot\mathcal L
\]

becomes the two-sided context monoid

\[
C(\Sigma^*)=\Sigma^*\times(\Sigma^*)^{\mathrm{op}},
\qquad
(u,v)(a,b)=(ua,bv),
\]

acting by \(x\mapsto uxv\). In a grammar, an occurrence is a derivation path; its context is the product of the sibling contexts along that path. Replacing that occurrence takes \(O(h)\) path copying at path height \(h\). The identity supplies exact surgery once the occurrence has been located. It supplies neither a row locator nor a logarithmic height bound. [One-hole word contexts](https://github.com/spin-arb/species-calculus/blob/master/library/constructions/one-hole-word-contexts.md)

Phase has an equally concrete word-algebra contract. The equation

\[
xz=zy,\qquad x\ne\varepsilon,
\]

has the canonical form

\[
x=uv,\qquad y=vu,\qquad z=(uv)^k u,
\qquad v\ne\varepsilon.
\]

It records exactly how a periodic spelling crosses a changed cut. It is useful for transporting a mark or joining cyclic spellings; it does not discover the cut. [Conjugacy equation](https://github.com/spin-arb/word-algebra/blob/16cb8a27bc07c46e80545fc7da26bbe0eb17ed27/library/laws/conjugacy-equation.md)

## 3. What interval order buys

On a maximal run of \(L\), LF is a translation and the emitted letter is constant. The run partition therefore presents LF as a labelled finite interval exchange.

Suppose \(f\) and \(g\) are bijective piecewise translations of an interval, with \(k\) and \(k'\) pieces. Their composition has at most

\[
\boxed{k+k'-1}
\]

pieces.

**Proof.** Retain the \(k-1\) internal boundaries of the first partition. The images of its pieces form a disjoint interval partition. Each of the \(k'-1\) boundaries of the second partition lies inside at most one of these image intervals, so pulling it back creates at most one additional cut. On each resulting piece, translations compose and constant output words concatenate. There are at most \(k+k'-2\) cuts. ∎

The source of power is the combination of interval order and disjoint images. Each new boundary is paid for once.

A Rauzy step chooses its section from the terminal source and image intervals. The shorter terminal interval is removed; the affected return itinerary becomes a two-piece concatenation, with the corresponding length subtraction. After rescaling, this acts again on interval exchanges. The usual nondegenerate step preserves the number of exchanged intervals. Equal cuts and invariant components require merging or splitting; extended branching Rauzy induction treats these cases and realises first returns to cylinders through finite chains carrying word morphisms. ([arxiv.org](https://arxiv.org/html/2511.22588v2?utm_source=chatgpt.com))

For the decoder, the natural exchange alphabet names continuity pieces, potentially one per run. Mapping those names to bytes is an exact word morphism. It does not reduce the number of geometric events required to find the return.

There is a stronger output bound for sparse sections. Suppose \(A\) has \(a\) interval components, its certified return map has \(r\) constant-word translation bands, and \(B\subseteq A\) has \(b\) components. Let \(s\) count adjacent pairs inside \(A\) where membership in \(B\) changes. Then the return to \(B\) has at most

\[
\boxed{K\le \min\{|B|,\;b+(r-a)+s\}}
\]

bands.

The argument charges each split to the first input-band boundary or section-membership boundary encountered by an initially adjacent pair. Invertibility makes this charge injective: tracing backwards to the first pair in \(B\) recovers the originating split. This is the boundary argument underlying the repository’s [nested-return theorem](https://github.com/lmmx/mibz2/blob/85f34db2a3ad2ac4a77d9802928288609f9d7814/frontier/atlas/products/2026-12-02-nested-return-induction.md).

That theorem bounds the resulting representation. A propagation constructor can still take \(Q\le HK\) band visits, where \(H\) is maximum return depth. For the general permutation \(x\mapsto x+1\bmod n\), constant output \(W\), and section \(\{0\}\), the result is one return labelled \(W^n\). Scalar propagation nevertheless takes \(n\) steps.

Homogeneity supplies an escape in that example: repeated-word exponents can be carried algebraically. The repository’s affine-repeat calculus represents the stopped rotation with at most three records and computes powers with \(O(\log n)\) record operations. Its source of power is the identity \(W^aW^b=W^{a+b}\). This is a result for a certified common word, not a prediction about heterogeneous Wikidata excursions. [Affine repeated-word absorption](https://github.com/lmmx/mibz2/blob/85f34db2a3ad2ac4a77d9802928288609f9d7814/frontier/atlas/products/2026-12-02-affine-repeat-absorption.md)

The distinction is operational: few final bands do not imply few constructor events, and few word expressions do not imply cheap emission.

## 4. A larger coordinate calculus needs a different bound

For affine maps on affine-subspace domains, a composition branch has domain

\[
U_i\cap f_i^{-1}(V_j).
\]

This remains affine. Consequently \(k\) branches followed by \(k'\) branches give at most

\[
\boxed{kk'}
\]

raw branches. Independent coordinate partitions realise all \(kk'\) nonempty intersections. Outputs that are affine vectors of a fixed length also compose by substitution and stacking. Their storage must still be charged; a long output matrix is not small merely because it is linear.

Arithmetic progressions have the same general difficulty. Residue-class-wise affine maps belong to the established RCWA calculus. Closure under composition holds, but interval-style additive closure does not. ([stefan-kohl.github.io](https://stefan-kohl.github.io/rcwa/doc/chap2.html?utm_source=chatgpt.com))

Here is an exact obstruction, with no output labels involved.

Choose coprime \(m,n\ge2\), and define bijections of \(\mathbb Z\):

\[
f(x)=x+mn^2(x\bmod m),
\qquad
g(x)=x+n(x\bmod n).
\]

Each translates its residue classes into themselves. Thus \(f\) has \(m\) branches and \(g\) has \(n\). Since \(f(x)\equiv x\pmod n\),

\[
g(f(x))=x+mn^2r+ns,
\qquad
r=x\bmod m,\quad s=x\bmod n.
\]

The Chinese remainder theorem gives \(mn\) nonempty pair classes, and all their displacements are different. Indeed, equality of two displacements would give

\[
mn(r-r')=s'-s,
\]

forcing \(r=r'\) and \(s=s'\).

Any affine formula agreeing with this composition on an infinite arithmetic progression must have slope one: the displacement from \(x\) takes only finitely many values. Such a branch can therefore cover only one of those \(mn\) displacements. Exactly \(mn\) residue branches are necessary.

This is a lower bound in the RCWA representation on \(\mathbb Z\). It is not a lower bound for arbitrary finite encodings or circuits. It is sufficient to rule out an additive theorem based solely on replacing intervals by residue classes.

A tractable successor therefore needs **admissible sections with a return theorem**, not just domains closed under intersections.

## 5. A closed induction with different return words

There is such a theorem for linear sequential machines. It gives an ordinary cyclic BWT, an actual shrinking first-return operation, and a separation from constant-word pieces.

Let \(V=\mathbb F_2^d\), with vectors represented by integers \(0,\ldots,2^d-1\). Write \(x_j\) for bit \(j\), and choose

\[
b(x)=x_0+c_1x_1+\cdots+c_{d-1}x_{d-1}.
\]

Define the companion map

\[
A(x)=\lfloor x/2\rfloor+2^{d-1}b(x).
\]

Assume its characteristic polynomial is primitive. Thus \(A\) cycles through all nonzero states. Set

\[
N=2^d-1,\qquad L[i]=b(i+1),\quad 0\le i<N.
\]

Identify \(V\) with \(K=\mathbb F_{2^d}\) so that \(A\) becomes multiplication by a primitive element \(\alpha\). Let \(\ell:K\to\mathbb F_2\) be the corresponding output functional.

For marked row \(p\), write \(z\in K^*\) for the field coordinate of \(p+1\). For each divisor \(e\mid d\), choose the section

\[
H_e=z\,\mathbb F_{2^e}^{\,*},
\qquad
h_{d,e}=\frac{2^d-1}{2^e-1}.
\]

The section contains the mark by construction. No discrete logarithm is needed to place it there.

### Theorem

The following statements hold.

1. The column has standard permutation
   \[
   LF(i)=A(i+1)-1.
   \]
   It is the cyclic BWT of a primitive word.

2. First return to \(H_e\) has constant return time \(h_{d,e}\). In the section coordinate \(x=zy\), its transition is
   \[
   y\longmapsto\beta y,
   \qquad
   \beta=\alpha^{h_{d,e}},
   \]
   where \(\beta\) is primitive in \(\mathbb F_{2^e}\).

3. Its ordered output is
   \[
   W_{d,e}(y)=
   \ell(zy)\,
   \ell(\alpha zy)\cdots
   \ell(\alpha^{h_{d,e}-1}zy).
   \]
   As a vector of bits, this word is linear in the \(e\) coordinates of \(y\).

4. For \(f\mid e\mid d\), induction first to \(H_e\) and then to \(H_f\) equals direct induction to \(H_f\), including the output and original clock.

5. If \(h_{d,e}\ge d\), all \(2^e-1\) return words are distinct.

### Proof

First consider the full column \(D[x]=b(x)\), including \(x=0\). The coefficient of \(x_0\) is one, so every pair \(D[2j],D[2j+1]\) contains one zero and one one. Each symbol occurs \(2^{d-1}\) times.

Before position \(x\), its own symbol has occurred exactly \(\lfloor x/2\rfloor\) times. Every complete preceding pair contributes one occurrence; if \(x\) is odd, the preceding member of its pair is the other symbol. Hence

\[
\operatorname{std}(D)(x)
=
\lfloor x/2\rfloor+2^{d-1}b(x)
=A(x).
\]

Now \(D[0]=0\) and \(A(0)=0\). Removing this first occurrence of the least symbol removes row zero and stable rank zero. Every remaining row index and stable rank decreases by one. Therefore

\[
\operatorname{std}(L)(i)=A(i+1)-1.
\]

Primitivity makes this one cycle on \(N\) rows. The necklace correspondence then gives an ordinary primitive cyclic BWT.

For \(x=zy\in H_e\), return at time \(j>0\) means

\[
\alpha^jzy\in z\mathbb F_{2^e}^*
\iff
\alpha^j\in\mathbb F_{2^e}^*.
\]

The cyclic group \(K^*\) has order \(2^d-1\). Its subfield subgroup has order \(2^e-1\), hence is generated by \(\alpha^{h_{d,e}}\). The least positive return time is exactly \(h_{d,e}\), and that generator has order \(2^e-1\). This proves the second statement.

Each map

\[
y\longmapsto\ell(\alpha^jzy)
\]

is \(\mathbb F_2\)-linear. Their ordered collection proves the third statement.

For nested divisors,

\[
h_{d,e}h_{e,f}=h_{d,f}.
\]

Concatenating the successive \(H_e\)-return words lists the symbols with exponents

\[
jh_{d,e}+r,
\qquad
0\le j<h_{e,f},\quad 0\le r<h_{d,e},
\]

in increasing order. These are exactly the exponents \(0,\ldots,h_{d,f}-1\) of the direct return word. The destination multiplier is also the same.

Finally, after \(d\) companion shifts, the state \(A^d x\) consists of the first \(d\) emitted bits. Equal first-\(d\) outputs imply \(A^d x=A^d x'\), and invertibility gives \(x=x'\). Thus return words of length at least \(d\) distinguish every starting state. ∎

This is a genuine renormalisation on field states, word outputs and clocks:

\[
\left(
\mathbb F_{2^d}^*,\;\alpha,\;\ell,\;1
\right)
\longmapsto
\left(
\mathbb F_{2^e}^*,\;\alpha^{h_{d,e}},\;W_{d,e},\;h_{d,e}
\right).
\]

It has **one transition branch after every admissible induction**. The output remains a linear sequential program. The finite-field content is classical subfield decimation and interleaving of maximal-length sequences; the contribution here is its transport into standardisation and word-preserving BWT induction. It is not a claim of new finite-field mathematics. ([math.ias.edu](https://www.math.ias.edu/~goresky/pdf/algebraic0.pdf?utm_source=chatgpt.com))

The distinction from constant-word bands is exact. Take \(d=2e\). Then

\[
h_{d,e}=2^e+1\ge d.
\]

There are \(2^e-1\) different return words. Any representation requiring one constant emitted word on each piece needs at least \(2^e-1\) pieces. One parameter-dependent linear generator represents them all.

For \(d=16,e=8\), this means \(65{,}535\) rows, \(255\) section states, and \(255\) different return words of length \(257\), governed by one return law.

Three properties make this cheap:

- **Companion coordinates identify row rank with register state**, by the standardisation identity.
- **Subgroup cosets make the first hit algebraically known**, giving the constant return time.
- **Linearity generates the varying output words**, without storing one spelling per state.

None follows merely from a large number of numeric strings in a text. An exact global register model should not be expected on ordinary Wikidata blocks. Even within the theorem, prime \(d\) permits only the full section and the singleton section.

## 6. The computation supplied by the theorem

A long return word must remain a program. Storing its complete observation matrix would cost \(h_{d,e}d\) bits and would discard much of the benefit.

Choose a fixed batch width \(w\), and compile

\[
J=A^w,
\qquad
\mathcal O_w=
\begin{bmatrix}
b\\
bA\\
\vdots\\
bA^{w-1}
\end{bmatrix}.
\]

This is the observability matrix of a linear sequential machine. A batch computes

\[
\text{output}=\mathcal O_w x,
\qquad
x\leftarrow Jx.
\]

The coefficients occupy \(d^2+wd\) bits. They are reused for every batch. Evaluation uses Boolean arithmetic and fixed-address coefficient accesses, followed by output stores. For LF traversal the resulting symbols are written in reverse traversal order.

There is no large successor-table read inside the generated excursion. Dependence between successive register states remains, but it is arithmetic dependence, not a chain in which each memory read supplies the address of the next.

Classical LFSR jump-ahead computes \(A^h\), often through polynomial reduction modulo the characteristic polynomial. It supplies the endpoint. The observation map supplies the skipped output. Both are needed for inversion. ([gerad.ca](https://www.gerad.ca/en/papers/G-2006-62.pdf?utm_source=chatgpt.com))

### The constructor is explicit

The binary family has a narrow recogniser.

Require \(n+1=2^d\), encode the two ordered symbols as bits, and scan \(x=1,\ldots,n\). At \(x=2^j\), acquire

\[
c_j=L[2^j-1].
\]

At every other \(x\), all its set-bit basis positions have already occurred, so verify

\[
L[x-1]=\operatorname{parity}(c\mathbin{\&}x).
\]

Require \(c_0=1\). This takes one sequential pass over the column and a register-sized coefficient vector. On success, the proof gives LF directly. The initial state is \(p+1\); no row permutation or orbit-coordinate table is constructed.

The verified linear emitter reproduces the marked LF walk even without a primitivity test. The subfield theorem additionally needs the primitive hypothesis. Certifying order generally uses the factorisation of \(2^d-1\); that factorisation must be supplied, obtained from a fixed certified catalogue, or charged. It cannot be hidden inside an assertion of polynomial acquisition.

The source of the acquisition saving is especially restrictive: the useful coordinates are already the row numbers. Finding a conjugacy by walking the cycle and assigning new coordinates would reintroduce the chain.

### What the present decoder does differently

The production Open representation attaches a fixed dictionary code to each band and wires retained rows into explicit return edges. Its word construction uses literal and concatenation representations, and its consumer uses materialised spellings. Same-partner spirals and parallel segment emission are part of that machinery. [Open kernel](https://github.com/lmmx/mibz2/blob/85f34db2a3ad2ac4a77d9802928288609f9d7814/src/open.rs), [endpoint induction](https://github.com/lmmx/mibz2/blob/85f34db2a3ad2ac4a77d9802928288609f9d7814/src/open/endpoint.rs), [parallel emission](https://github.com/lmmx/mibz2/blob/85f34db2a3ad2ac4a77d9802928288609f9d7814/src/open/lanes.rs).

The field kernel supplies a computation absent from those interfaces:

\[
(\text{generator},\text{coordinate},\text{clock})
\longmapsto
(\text{new coordinate},\text{generated word}),
\]

with different words for different coordinates and no separately materialised edge or spelling for each represented start.

The current decoder can produce the same bytes. It does not perform this bulk operation. The proposed kernel is a computational design based on existing mathematics; its advantage on real Wikidata remains unestablished.

The first-return theorem certifies that the generator can participate in induction. Its emission saving comes from linear generation in accessible coordinates. Induction does not confer an additional speedup on an already compiled register emitter.

### The cost must include acquisition

Let \(D_{\mathrm{build}}\) and \(D_{\mathrm{use}}\) denote dependent random-read depth during construction and consumption; also record total random reads, streaming traffic, coefficient work and output stores. With several decoding lanes, total reads and critical-path depth are different quantities.

For a generated excursion, the desired change is

\[
D_{\mathrm{use}}:
\quad
\text{successor reads throughout the excursion}
\;\longrightarrow\;
\text{entry and exit handling}.
\]

A local model must pay for its guard, coordinate conversion, exceptions and fallback. A small generator whose coordinates require a row-indexed lookup at every step has not achieved this change.

The relevant practitioner precedent is superalphabet inversion: Kärkkäinen, Kempa and Puglisi reduce cache misses by emitting multiple symbols per access, and separately overlap independent traversals to reduce the cost of the remaining misses. A parameterised generator extends the former contract when it can avoid constructing and fetching a separate output record for each state. ([cs.helsinki.fi](https://www.cs.helsinki.fi/u/tpkarkka/publications/dcc2012.pdf?utm_source=chatgpt.com))

The paid Wikidata evidence makes the acquisition requirement concrete. The surgical top-trigram constructor produces a consumer with \(2{,}832{,}044\) edges, but its recorded held-out construction and emission take \(427\)–\(467\) ms against \(260\)–\(298\) ms for the matched four-lane Open control. Its constructor executes about \(12\) million endpoint steps and writes \(4.47\) million rules. These are archived Haswell-VM measurements, not new timings. A smaller return product is already compatible with a slower decoder. [Constructor receipt](https://github.com/lmmx/mibz2/blob/85f34db2a3ad2ac4a77d9802928288609f9d7814/frontier/atlas/constructors/2026-12-02-top3gram-v5-multisentinel-induction.md)

The generator therefore has to remove both endpoint discovery work and spelling materialisation where it is used. Saving only the final traversal is insufficient.

Entropy remains an information floor. For a specified source distribution, expected lossless description length is bounded below by its entropy; the decoder must also write the requested output. This does not impose an entropy-sized number of *dependent random accesses*. Nor is empirical \(nH_k\) a pointwise lower bound for every individually structured word: a register sequence can have balanced local statistics and a short generating description. The attainable target is sequential input acquisition and output traffic with inexpensive intervening computation. ([people.math.harvard.edu](https://people.math.harvard.edu/~ctm/home/text/others/shannon/entropy/entropy.pdf?utm_source=chatgpt.com))

## 7. Three experiments with rejection criteria

Use a small frozen selection of held-out Wikidata blocks. The existing decoder may supply exact orbit order, contexts and return words as an oracle for structural screening. That oracle receives no acquisition credit.

### 1. Test a fixed linear sequential model

Select contiguous output windows beginning in the expensive residual sectors, with positions and window lengths fixed before fitting. Use the eight ordinary byte bit-planes and a one-byte clock. Test a state budget of \(64\) bits.

Run Berlekamp–Massey on each bit-plane, stopping a candidate as soon as its linear complexity exceeds \(64\). For survivors, require a common recurrence within the state budget and verify the remaining window exactly. Record how much measured Open edge work the accepted windows cover.

**Negative result:** a bit-plane requiring more than \(64\) state bits rules out that linear sequential generator on the window. If the surviving windows cover too little edge work to pay even the minimum entry and exit costs, reject this fixed-encoding, fixed-budget fast path on the sample.

This does not reject nonlinear generators, arbitrary coordinate changes or a different segmentation. It tests a named machine class with a concrete memory budget.

### 2. Test numeric coordinates through an actual induction

For fixed digit lengths \(k\in\{2,3,4\}\) and multiplicities \(q\in\{1,2,4,8\}\), test the chart

\[
i=b+qv+\ell,
\qquad
0\le\ell<q,
\]

where \(v\) is the numeric value of the row’s \(k\)-digit forward context and \(\ell\) is its occurrence lane. Count missing values, unequal multiplicities and intervening nonnumeric rows. Fix an exception budget before inspecting the result.

For accepted charts, use FL so that contexts shift as

\[
v\longmapsto (10v+c)\bmod 10^k.
\]

Test a fixed catalogue—for example, one affine feedback rule modulo \(10\) per lane, with explicitly represented lane updates. Verify both successor coordinates and emitted digits.

Then perform a real first-return test. Retain all states outside the chart and a fixed subsection inside it, such as contexts beginning with `00`. Compute exact returns, preserving destinations, complete words and original lengths. Measure the growth of the same guarded representation under induction, including exceptions and exits.

**Negative result:** failure of the rank chart rejects this complete-context numeration model. Failure of the feedback or induced-word representation rejects the specified numeric transducer. Excessive exit frequency rejects its ability to amortise random accesses even if the one-step chart is compact.

The property being tested is coincidence of rank and context together with a cheap successor law. The occurrence of many decimal strings establishes neither.

### 3. Price the constructor of one surviving family

First compile the survivor from oracle-supplied certificates and measure its consumer against the current decoder. Include coefficient loads, output expansion, guards, coordinate transitions and fallback.

If it cannot save time with a free constructor, reject the representation.

For a survivor of that test, acquire and verify its certificate directly from the actual column-producing path. Charge every attempted recognition, failed candidate, temporary structure, exception record and fallback. Compare complete construction plus emission against the matched current decoder, recording dependent-read depth as well as time and bytes.

**Negative result:** if acquisition consumes the consumer saving, reject that constructor for the certified family. If the saving disappears when coordinates and exits are paid, reject that application of the generator.

The acceptance condition is

\[
\boxed{
C_{\mathrm{recognise}}
+C_{\mathrm{verify}}
+C_{\mathrm{compile}}
+C_{\mathrm{adapt}}
+E_{\mathrm{generate}}
<
C_{\mathrm{current}}+E_{\mathrm{current}},
}
\]

with exact output and a measured reduction in the dependent-read work it replaces.
