# A scaled addition recovers the entire label · 22:29–22:32

The split XOR reader of §201 works. But what if **the only answer is the next address itself**, treated as a 32-bit register that can also serve in the ordinary arithmetic of decoding the previous address? The following changes how the spare capacity is defined.

Write $Z_i$ for the 32-bit name arriving for the ith visit on a lane and $Z_{i+1}$ for the loaded name at $Z_i\bmod2^p$. The indices here count *lane* steps. Each label is any desired 25-bit word. Require
$$
                   w_i=((Z_i+4Z_{i+1}-64)\bmod 2^{32})\gg 7 .
$$
This is one x86 scaled address calculation and one logical shift. No lookup, branch or auxiliary operand. We still mask the link on its dependent path. Define $Z_i=32D_i+a_i$ with $a_i$ an ordinal in [0,32). Take any seeds $u_i\in[0,4)$ and form
$$
 D_i=4w_i+u_i-4D_{i+1}\pmod{2^{27}}.
$$
This is the same nilpotence idea over a different ring. It needs 14 terms regardless of the structure of the permutation. A cycle of length one is no exception. Our address colour $C_i=D_i\bmod 2^{p-5}$ needs only eight terms at p=20. We will make all ordinals distinct within each colour.

### Carry is an interval problem

The residue in the low 7 bits before shifting is intended to be
$$
                    32u_i+a_i+4a_{i+1}-64 .
$$
Keep this between 0 and 127 **for any** $a_i$ at its source. This requires the following at the destination.

| Seed on incoming edge | Allowed ordinal |
| ---: | --- |
| 0 | 16 through 31 |
| 1 | 8 through 31 |
| 2 | 0 through 24 |
| 3 | 0 through 16 |

For seed 3 and a=16 the largest residue is 127. This sufficient condition makes all further choices within each colour independent of every other colour. In order of decreasing seed assign the least available allowed ordinal. Both ends of the intervals are nondecreasing, so exchanging an inversion preserves the intervals. Equivalently, with counts by seed within one colour written $n_j$, Hall's conditions are exactly
$$
 n_0\le16,\quad n_0+n_1\le24,\quad n_3\le17,\quad n_3+n_2\le25,\quad\sum n_j\le32.
$$
Any mixed subset meeting both of the two middle sides has union of all 32 slots. The other subsets are nested. The ordinal in a bucket may thus be assigned by prefix counts alone. At no point did we need to see an actual predecessor's ordinal. One position gets a name by its own bounded forward context and the seed at its unique predecessor.

### The collision theorem applies

For a given t-bit colour c the recurrence uniquely determines the next t seed bits in steps of two (last possibly partial). Determine $u_i$ by reduction modulo four, then the next colour modulo $2^{t-2}$ by subtraction and exact division, and repeat. For two equal colours at a separation d with $2d<t$, their compatibility implies
$$
 (1-(-4)^d)c=\sum_{a=0}^{d-1}(-4)^a(4w_{i+a}+u_{i+a})\pmod{2^t}.
$$
The coefficient is odd. At most $4^d$ values of c can work, one for each choice of the first d seeds. Thus the cancellation in §202 holds also for scaled **addition**.

For a count restricted to a subset of s incoming seeds, extend each window to the left by that incoming seed. Use clusters with gaps of at most R (instead of R−1), cycles longer than rR. Each cluster begins at probability $2^{-t}s/4$. Each further visit gap d inside a cluster costs at most $2^{-\min(t,2d)}$ by ignoring the new incoming restriction and considering only the new seed bits. For the first internal gap the compatibility count is at most $2^{\min(t,2d)}$, cancelling this factor. Hence use the same bound with $\mu=ms/(4\cdot2^t)$, $\alpha=\sum_{d=1}^{R}2^{-\min(t,2d)}$ and R in place of R−1 in the numerator. Use the relevant Hall threshold in place of K. For p=20 and $m\le320,000$, with r=11,15,12,15,19 respectively on the displayed inequalities, the sum of failure bounds is **less than 0.012**. Thus cycles longer than 152 suffice for one trial to succeed with probability at least 0.988. The claim concerns genuinely independent uniform seeds. The empirical trial can use a fixed deterministic hash.

Even on success this arithmetic is just one step of a decoder. The start of each lane needs a **full** Z, although each address uses only the low p bits. There is a price for building the high parts of D at every position. A pure fixed power-of-two multiply and XOR can alternatively avoid numerical carries at all, by taking $w_i=(Z_i\oplus(4Z_{i+1}\bmod2^{32}))\gg7$ and using the same recurrence with XOR and no coupling of ordinals, but still propagating the high bits.
