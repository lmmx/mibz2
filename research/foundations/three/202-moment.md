# A capacity theorem for arbitrary spellings · 22:26–22:28

Let the label width be b bits and the memory word W. Let $t=b-(W-p)+h$, $R=\lceil t/h\rceil$, $K=2^{p-t}$, $\mu=m/2^t$ and
$$
                    \alpha=\sum_{d=1}^{R-1} 2^{-hd}.
$$
Use §201 with random **independent uniform** h-bit seeds at each position. Each desired colour c at a position specifies a word of exactly t bits of the consecutive seeds, obtained by XOR with a known t-bit pattern, since seed j appears uncombined with any other seed at offsets hj through hj+h−1, clipped at t. The pattern comes only from the desired labels. Count $N_c$ the number of times colour c occurs.

**Theorem.** Suppose every permutation cycle has length greater than $r(R-1)$ for some integer $1\le r\le K+1$. Then the probability of *any* capacity failure is at most
$$
\frac{1}{\binom{K+1}{r}}\left[
       2^t\frac{\mu^r}{r!}+
       \sum_{j=1}^{r-1}\binom{r-1}{j-1}\frac{\mu^j}{j!}
                    (R-1)\alpha^{r-j-1}\right].
$$
For R=1 omit the sum.

**Proof.** Failure implies $\sum_c\binom{N_c}{r}\ge\binom{K+1}{r}$. Consider r selected starts on the cycles. Divide them into j clusters separated by gaps of at least R, the others having gaps d less than R. On every occupied cycle there is a separating gap by the hypothesis. Even the last cluster can be enumerated linearly because we know its start. Choose all j initial positions as an unordered set in at most $m^j/j!$ ways. Order them e.g. by input ID to specify positive cluster sizes in $\binom{r-1}{j-1}$ ways. Then specify internal gaps, which determines all r positions or gives an invalid choice. A fixed colour prescribes $jt+\sum hd$ independent bits in the union of these overlapping windows. Assignments can be inconsistent, which only lowers the probability.

With no internal gap there are $2^t$ possible colours. With an internal gap d pick the first such gap in our enumeration. For its two windows to have colour c requires
$$
              c_{a+hd}=c_a\oplus e_a,\qquad 0\le a<t-hd,
$$
where e is determined by the original labels. Thus only the first hd bits of c are free and there are at most $2^{hd}$ consistent colours. This cancels that gap's probability factor. Sum over its R−1 possible lengths and over all remaining internal gaps with their factors. The displayed formula follows by Markov. This cancellation controls even long runs of identical words. Treating neighbouring colours as independent or applying the union bound to the single worst colour would both miss it.

### Concrete version

For W=32, b=25, p=20, h=2 take r=19, so t=15, R=8 and K=32. At $m=320,000$ the upper bound is less than **0.00559**. Here is an extension to **every length from one to 320,000**, for the kth power of a single lap with $1\le k\le16$. The cycle lengths are equal, call them L, with at most 16 cycles. The theorem applies for L>133. Otherwise failure requires at least 528 equal-colour pairs. If $15\le L\le133$, positions on different cycles are independent and uniform. Within one cycle take the shorter distance d between a pair. The second window ends within $d+8\le L$ steps from the first (using $\lfloor L/2\rfloor$). Equality has probability $2^{-15}$ even if they overlap. In a linear bit string equality after XOR at offset hd imposes one independent constraint per bit, by taking the later bit in each equation in increasing order. So the total failure bound is at most $\binom{2128}{2}2^{-15}/528<0.131$.

For $L<15$ compare just the first $2\lfloor L/2\rfloor$ bits if smaller than 15. This still has no wrap in that orientation. Across cycles these bits are independent and uniform. When L≤2 all m positions fit even in one colour. Otherwise $\binom{16L}{2}2^{-2\lfloor L/2\rfloor}/528<0.535$ for $3\le L<15$. This completes the claim, with constant expected attempts under resampling. No properties of the labels are required. The interval through 320,000 covers the actual visit counts, including the small blocks. The deterministic seeds used for a real program are a separate experiment.

In particular, knowing one labelled lap as a relation suffices to compile, with constant expected linear work, a 32-bit table where **one actual load delivers a link and any prescribed one-to-three-byte spelling**, with one fixed arithmetic reader for the whole family, no other reads. The map for a block can be constructed by examining eight consecutive powers at each logical position independently, then a 32,768-bin histogram and placement. The finite window is why the construction does not have to be given a chronological solution or even starts in that order. The table has exactly $2^{20}$ available positions, of which only m are written. There could be an enormous cost to that distribution of writes and to using such an array sparsely. The proof makes no claim that the full relation itself is cheaply acquired.
