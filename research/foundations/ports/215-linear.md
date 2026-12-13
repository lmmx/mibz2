# Remove the global checksum calculation · 23:07–23:09

This strengthens §214 in the direction that matters most for the use of this example. It is possible to have an input **affine over bits** in the messages and in c, with all parsing fields, length and both CRCs constant. At fixed c every compressed bit is a constant, a literal or its complement, or a sum of two message bits possibly complemented. The choices of message bits are all independent. The unselected setting of a control costs no wider field. It is unnecessary to compute a single unknown image, even locally, to construct the source. The aim is a test of execution, not a compact representation of the data. The input is deliberately redundant.

First observe that the two letters of a pair type always occupy adjacent MTF ranks at a pair boundary. They start adjacent. A completed pair puts them at the front, and a whole different pair or a separator leaves them adjacent. Let m be the lower of the ranks, a fixed number independent of orientation, and let z be the parity of the letter there (initially zero, thereafter the complement of the previous orientation of this type). For orientation t the first rank is $m+(t\oplus z)$. **The second rank is always $m+1$.** The four bits of the first code are each affine in $t\oplus z$, including when m=0. Thus a single orientation can affect at most two nibbles, its own first and the next first of the same type. Each actual switch is used in two orientations. At most four nibbles per control. All these assertions allow arbitrary fixed, known addresses of other letter types.

### Cancel the message before calculating any image

Take $b\ge8$, $k=b-6$, $Q=2^k$. In *every* group make the first six local layers have zero controls. The remaining k layers act as 64 independent Q-lane butterflies, called sectors. Indeed the first six steps fix the low six bits of v at the top of the local register. They are precisely the reversal of the high six bits of r. They are never paired across in the remaining k steps. At fixed sector number $s=\lfloor r/Q\rfloor$ the initial lane of this smaller butterfly is $J_k(r\bmod Q)$. Its switches are at fixed positions of the larger one, by deleting the sector field as we earlier deleted g.

With the same L and G convention as §214 choose any nonempty subset D of $0,\ldots,32$ with
$$
                    \sum_{s\in D} X^{8 L_* Qs} =0 \pmod G .
$$
Such a choice exists by dependence of 33 vectors in dimension 32. In group g take $Q/2$ independent messages of k bits each, interpreted as in §213. **Copy this smaller butterfly unchanged into all sectors in D**. In the remaining sectors use all-zero controls except for the checksum adjustment below.

Compare the resulting plaintext to zero messages at the same c and the same adjustment. The only changes are in the last k coordinates of the result of segment three, and the images of this difference by $J_1$ and J in the next two segment results. Both maps are linear over bits, and bit changes always flip the LSB of a byte. For each $r\bmod Q$ these differences depend on g and the messages but are the same for every $s\in D$. The CRC change is a sum of multiples of the displayed zero. This uses the equality of **action at different output positions**, without ever calculating the action in the source compiler.

### Cancel the steering bits

Use the last 64 r positions of each group for the correction, with zero controls except on the final local layer. They belong to sectors outside D since $B\ge256$ and $33Q\le B-64$. The control at pair $J_{b-1}((B-64)/2+j)$ for $0\le j<32$ alters exactly positions $r=B-64+2j$ and its successor. These pairs are partitioned by sector as necessary. Give them the *same* 32 correction bits across **every** g. Relative to the base columns of §214, there is a unit shift by a power of X and the extra factor
$$
       \sum_{u=0}^{A-1} (X^{8L_*B})^u
        =(1+X^{8L_*B})^{A-1}=(1+X^{8L_*})^{B(A-1)} .
$$
Equality follows by squaring over the two-element field and A and B being powers of two. Since the original columns spanned, their common factor $1+X^{8L_*}$ is a unit modulo G, or else their span would be contained in a proper ideal. Thus these columns still span, independent of a and b.

At zero message and correction the $\Pi$ result differs from its c=0 value only by the same low a bits c on all lanes. All remaining changes are fixed linear images of these. Thus the required correction bits are **affine in c** for any prescribed CRC, independently of all messages. For the communication code c is public, so they can just be supplied as constants. In fact it suffices to generate the base checksum once, and the effects of the a unit vectors by the fixed XOR changes, with no unknown butterfly ever evaluated.

This version uses only $A Q/2=M/128$ terminals sending k bits each. Copying one control at most 33 times, then using the input projection argument, still costs a bounded amount independent of h. Out of each recipient extract just one sector in D. It gives the same recovery network at height k. Using k a sufficiently small constant fraction of h proves the fixed-wire conditional lower bound on this much simpler source as well. The denser version of §214 remains useful for finite tests. No collision or decoding claim on Wikidata follows from the construction.
