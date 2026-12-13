# Exact dependence on placement, on unchanged valid files

The complexity claim above leaves physical cost almost unconstrained. Take a narrower question. Split the bits of an actual compressed file among two sites. Give both the entire fixed wiring and coding scheme, arbitrary local computation and shared constants. Duplicated bits may already be available. The sites may exchange bits interactively, adaptively in either direction. Count all information transmitted, with no free timing channel. The second site must report **one specified decoded byte**. Can any invariant of the file alone predict this cost, even up to a constant?

## A family and a formula for every bit placement

In [switch](SWITCH.md) use four lanes encoding a pair $(A,T)$ of bits. For vectors x,y of m bits, do the following four updates for every i, starting from (0,0).
$$
 A\gets A\oplus x_i,\qquad
 T\gets T\oplus y_i A,\qquad
 A\gets A\oplus x_i,\qquad
 T\gets T\oplus y_i A.
$$
Thus A is restored and T is toggled by $x_i y_i$ even from any other lane. Use the first update on both pairs with A as the varying port, the second on just the pair with A=1 and T as port. Fixed frame changes transfer between them. Include extra straight layers and repeat the program to undo it, then advance by one lane. Each data bit is now taken literally or negated at known positions of a standard compressed file. Use observation port T after the first pass. The specified decoded byte is $x\cdot y\bmod 2$. All compressed occurrences of the x choices precede all occurrences of the y choices, by sorting groups (each followed by a straight group). All other bits are constants.

An underlying variable is locally known if a site sees **any** of its occurrences. It is either exclusive to site I, exclusive to II, or shared. These are all the site inputs on this promise. Define

* k as the number of products with one factor exclusive to each site,
* h as one if any other product has a factor exclusive to site I, zero otherwise,
* a as the number of variables exclusive to site I.

Then the exact worst-case deterministic communication to site II is
$$
 \boxed{\quad k+h\text{ bits for the specified byte},\qquad
              a\text{ bits for the whole answer}.\quad}
$$

Send the k private factors and, if needed, the one xor of all remaining terms unavailable at II. For the lower bound fix shared bits and irrelevant variables. When h=1 leave a single independent bit v at I as that xor by setting its partner to one and all other such terms to zero. Otherwise v is fixed. The residual function is $r\cdot c\oplus v$ on rows $(r,v)$ and columns c of length k. For a transcript rectangle R by C, fixing any column must give the same answer for every participating row, since II outputs. The difference of any two r values is orthogonal to the span of column differences. If that span has dimension d, there are at most $2^{k-d}$ r values and each fixes v in the rectangle. At most $2^d$ columns. Thus at most $2^k$ entries per transcript out of $2^{2k+h}$, giving the lower bound even when the output is private. The full answer determines every setting via its unique marked predecessor, so for fixed input to II there are $2^a$ different answers. Sending those variables trivially suffices.

Even randomized bounded-error protocols for the split between x and y require $m+2\log_2(1-2\epsilon)$ bits at worst for error $\epsilon<1/2$. On uniform inputs the sign matrix is Hadamard, spectral norm $2^{m/2}$. A transcript rectangle of area b contributes at most $2^{m/2}\sqrt b$ even with a column-dependent final sign. Apply Cauchy–Schwarz across at most $2^c$ transcripts and divide by $2^{2m}$ to bound correlation by $2^{(c-m)/2}$. This remains true on averaging the coins.

## Intervention, using the same files and the same amounts of private information

1. One cut just before the first y bit. All x at I, all y at II. **m bits for one byte and m for all bytes**. A sequential one-way decoder needs m bits of retained information about that prefix at this cut, even to emit this one byte. Include any earlier output it plans to reread.
2. Even m. Give each site two ranges of those same variable bits. Site I has the first half of x and the first half of y. Site II has the rest. Still m private input bits each. **One bit for that byte, m for the full answer**. The scheme is constructive. Each site reads a representative literal per local variable, xors the local products and combines the two parities. It never needs to follow the intervening visits. Fixed bits can be allocated as desired for balanced volumes if further intervals are allowed.

This is an unbounded difference under the scaling convention and a sharp finite statement in the real format. It is not a bandwidth estimate. Charging one bit per bit of information at a cut, retaining one side's whole input, shipping raw cache lines, and holding a programmable register that evaluates a family of products have different costs. No amount of refining an invariant of the **file alone** can give this law. Neither the file nor even the amount of initially private variable information changes. One must price the joint choice of which question and which placement. This also qualifies any claim that one should conserve the price of the whole answer when interested in an early part of it.

## Finite audit

switchfile.py and switchfile.txt. Use 12m+3 four-lane layers including straight padding. Identifier base 120 with alternating digit alphabets. Instead of 32 positions, this generator alters six low bits at each of six successive alternating-band high bytes before the final low. Both CRC effect matrices have rank 32 by elimination, giving chunk CRC zero. Build the template once at all-zero controls, then toggle only the specified positions. There are 16 compressed-bit occurrences per x and 8 per y. Independently for each file compare the literal walk, Python libbz2, mibz2 0.5.24 serial and three-thread decode, recompute the true cyclic order by prefix doubling requiring distinct rotations, check primary and every L entry, both CRCs, the full re-encoded bit image and the byte of interest. All 340 files over $1\le m\le4$ and five examples each at 17, 128 and 1,562. Thus 355 checked files. No public stream or implementation change.

For m=1,562 the proof gives $2^{3124}$ distinct valid files with 899,856 answer bytes, 831,534 compressed bytes, header through bit 17,535, fixed primary 824,868, both CRCs zero, query byte 112,475, first x bit 6,052,302, first y bit 6,452,174, last variable bit 6,652,094. Zero-based. The zero vectors and $x=y=e_0$ differ at **24 compressed bits** and 311,752 answer bytes. The independent command-line bzip2 tests also pass. File SHA-256 values c17ea6c5d06fa596e474884b81368e15a037cfdd16ea186682c0bb7cf7ab4914 and bbf0c2a811da4f269979bf1bd7934b175701a3e776eee3f109e7e3fd9e361831.

An unresolved scale question. The explicit marker IDs cost logarithmic length in the number of switches. Can the exact law be achieved with *linearly many output bytes* by interleaving multiple programs through shared partial labels? Trying to remove the IDs by sorting on the next low alone fails. Two adjacent switch destinations stay together under any common future context until that context distinguishes them. On many switches the information to create the next comparison can be as important as the bit being compared.
