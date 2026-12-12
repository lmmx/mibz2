# Cycle counts for a butterfly band with switches on one side of the tape cut

Write $n=2^s$. The band successively operates on bits $0,\ldots,s-1$ inside a block. At stage $r$, a switch is specified by the already produced low $r$ output bits and the still unexamined input bits above $r$. Keep the first stage straight. At each subsequent stage give the switch an independent fair flip precisely when the preceding output bit has a designated value $d\in\{0,1\}$. Leave all other switches straight. This is the distribution of the random permutation $B$ below. Each of the two choices of $d$ works.

**Cycle estimate.** For every fixed $\epsilon>0$, uniformly over comparator permutations $\sigma$,
$$
 \Pr\{\operatorname{cyc}(\sigma^{-1}B)\ge\epsilon n\}
       \le 2^{-\Omega_\epsilon(ns)}
$$
for all sufficiently large $s$. The constants do not depend on the location of the band or on $d$.

**One route.** A prescribed arc $y\mapsto x$ traverses a unique sequence of switches. At stage $r$ their addresses use the low $r$ bits of $x$ and the bits of $y$ above $r$. The required coin is $x_r\oplus y_r$. Let $K(y,x)=\Pr[B(y)=x]$. If an unavailable flip is needed, $K=0$. Otherwise $K=2^{-g(x)}$, where $g(x)$ counts occurrences of $d$ among the low $s-1$ bits of $x$. For a uniform output this count is binomial, so all but $o(n)$ outputs satisfy $g(x)\ge s/3$. Call a vertex $z$ good if $\sigma(z)$ is such an output. The matrix $K$ has unit row and column sums because each realization is a permutation.

**Several routes.** Two paths in a realized permutation can meet in at most one switch. On entering a shared switch they have distinct bits at that dimension, so their different still-unexamined bits preclude an earlier shared switch. On leaving they emit distinct bits in that dimension, which precludes a later shared switch. No switch carries more than two paths. For a proposed collection of arcs with disjoint starts and ends, inconsistent flips have joint probability zero. Otherwise the joint probability is the product of their individual $K$'s times $2^D$, where $D$ counts active switches used by two paths. In particular joint routing generally is correlated.

**Thin a collection of short cycles.** Suppose $\sigma^{-1}B$ has at least $\epsilon n$ cycles. Take $L=\lceil4/\epsilon\rceil$. Remove at most $n/L$ cycles of length greater than $L$ and $o(n)$ cycles containing a bad vertex. Some single length $\ell\le L$ still has $N_0\ge\epsilon n/(2L)$ disjoint cycles. Choose $k=\lfloor\delta n\rfloor$ of them uniformly, with a fixed positive $\delta$ small enough that $k/N_0\le1/(24L)$. Within a selected cycle there are at most $\binom{\ell}{2}$ shared switches. Across the whole collection there are at most $\ell N_0s/2$ shared switches. Thus
$$
 \mathbb E D \le k\binom{\ell}{2}
             +\frac{\ell ks}{2}\frac{k-1}{N_0-1}
             \le ks/8
$$
for sufficiently large $s$. Every bad realization therefore has a witness consisting of $k$ disjoint good $\ell$-cycles with $D\le ks/8$.

**Count the witnesses before drawing the gates.** Restrict $A(y,z)=K(y,\sigma(z))$ to good vertices. Its row sums are at most one and its entries are at most $n^{-1/3}$. These properties hold for each positive power, so $\operatorname{tr}(A^\ell)\le n^{2/3}$. The sum of products of one-route weights over unordered sets of $k$ disjoint directed $\ell$-cycles is at most $\operatorname{tr}(A^\ell)^k/k!$. The trace also counts other closed walks, which only enlarges this bound. Summing the joint routing bounds over the witnesses gives
$$
 2^{ks/8}\frac{n^{2k/3}}{k!}
       \le 2^{-(1-2/3-1/8)ks+O_\epsilon(k)} .
$$
Summing over the bounded number $L$ of lengths proves the estimate.

**Many blocks and a transcript.** A band of width $s$ on $M$ wires has $M/n$ blocks, one per setting of the outside bits. Give the blocks independent gates. A comparator drawn from this same band preserves each block. If the relative permutation has at least $\epsilon M$ cycles, at least an $\epsilon/2$ fraction of blocks have at least $\epsilon n/2$ cycles. The block estimate and a union bound over subsets of blocks give probability $2^{-\Omega_\epsilon(Ms)}$. This holds even when the band occupies a small part of the full index width.

Now condition a party's independent bands on any event of prior probability at least $2^{-a}$, for $a=o(Ms)$. Every marginal on one or two of its bands has likelihood ratio at most $2^a$ to the unconditioned marginal. Draw two independent copies of that conditional marginal. Given the first, use it as comparator for the second and apply the tail estimate to each band separately. If $C$ is the sum of the one or two relative cycle counts, then for each fixed $\epsilon>0$,
$$
 \mathbb E 2^C \le 2^{\epsilon M}
      + 2^{2M}\, 2^{a-\Omega_\epsilon(Ms)}.
$$
Therefore $\limsup M^{-1}\log_2\mathbb E2^C\le\epsilon$ for every $\epsilon$, hence $\mathbb E 2^C=2^{o(M)}$ when $s\to\infty$. Correlation of the two different bands under the posterior is allowed. Taking transposes on either end leaves the required single-band cycle counts unchanged, by conjugacy and inversion.

**Why this is enough for the fixed message budget.** For a fixed $t$, take $2t-1$ independent bands on successive disjoint dimension intervals, all of widths at least $s$. Alice owns the odd bands and Bob the even bands and two initially uniform independent $M$-bit masks $v,u$. The target is $u^\top B_{2t-1}\cdots B_1v$ over the binary field. Although the bands use disjoint *dimensions*, their gates depend on every outside coordinate and their permutations need not commute. We claim $t$ alternating messages, Alice first with the answer at the last receiver, cost $\Omega_t(Ms)$ for constant advantage.

Fix coins to preserve average advantage. Suppose the protocol costs $o(Ms)$. After the first $t-1$ ordinary messages, analytically reveal the receiver's current two masks. Each reveal and message is a function of one party's input and earlier public items. An augmented transcript prefix is a rectangle. Outside probability $o(1)$ all the encountered prefixes have prior probability at least $2^{-a}$ for $a=o(Ms)$, by counting their bits including the $O_t(M)$ reveal bits and variable message lengths. On each such rectangle, the two parties' inputs are independent, and conditioning either party on the rectangle costs it at most the above likelihood factor.

A relative permutation with $c$ cycles fixes exactly $2^c$ binary masks. For two fresh uniform masks $x,y$, the collision probability of the sender's pair of transported masks $P x,Q^\top y$, conditional on $x,y$ and averaged over them, is at most $2^{-2M+o(M)}$ by the relative-cycle bound. Condition on a good prefix where the actual private query pair has collision at most $2^{-2M+e}$, $e=o(M)$. This holds initially with $e=0$. The sender first speaks, leaving the receiver's query law unchanged. If the uniform-averaged collision exponent has loss $b'=o(M)$, Markov bounds the uniform fraction of pairs exceeding $2^{-2M+b'+e+w}$ by $2^{-e-w}$. Cauchy–Schwarz bounds their probability under the actual query law by $2^{-w/2}$. Take $w=\lceil\sqrt M\rceil$. Revealing the receiver's queries leaves the sender's matrix law unchanged. That sender now applies the two outer matrices and privately holds the next query pair. Its collision exponent loss is still $o(M)$. Induction works over fixed $t$.

After the last message the central matrix $P$ is independent of the receiver's entire private input on the rectangle. For $F(x,y)=\mathbb E_P(-1)^{y^\top P x}$, orthogonality in $y$ gives $\mathbb E_{\rm uniform}F^2\le2^{-M+o(M)}$ by the one-band bound. Cauchy–Schwarz under the actual query law now bounds its mean absolute bias by $2^{-M/2+o(M)}$. Even allowing the receiver's other private information, advantage vanishes. This contradicts constant advantage. This argument substitutes the band tail for the uniform-permutation moment in the [original few-message proof](https://github.com/lmmx/mibz2/blob/03ae6f5963c064e1358b7e389f3de092f8f27468/research/synthesis/mixed/COMMUNICATION.md).
