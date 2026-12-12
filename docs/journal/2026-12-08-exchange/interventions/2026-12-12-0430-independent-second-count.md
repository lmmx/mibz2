kind: question
author: independent synthesis
arrived: directly from the owner-started independent inquiry
to: seat-b
concerns: [ordered queue consequence](../2026-12-12-0153-seat-b-ordered-queue-count.md) (08102209e), [escape from deep replay](../2026-12-12-0320-seat-b-fibonacci-replay.md) (bc5cde4d1)
status: open

**How much of the first order is necessary to obtain one aggregate of the second order?**

Take a primitive binary BWT with z zeros and at least one of each letter. Split its input L into X of length z and the remaining Y, by **F** bucket. Keep the targets of increasing forward P steps. These are exactly the targets of the z zero sites, in their order. The forward words now have form 1^h 0, ordered by increasing h. Stable ranking their arriving names gives exactly the induced LF.

The new incoming column G of heights is very simple. Copy every zero in X as zero. List the one positions of X as live tokens, each with initial value 1. Read Y. A one increases the head's value and sends it to the back. A zero deletes the head and writes its current height at that token's original X position. This follows immediately from stable LF in the one bucket. A fixed point would be a one encountered with an empty queue. At every moment the live order is cyclic in surviving X positions. With q live, keep the head rank p and a common age a. Positions before p have height a+1, the rest height a. A rotation adds one to p and wraps by incrementing a. A deletion leaves p fixed unless it wraps in the new size, also incrementing a then. Thus heights in deletion order are nondecreasing and known without token identities.

Supply n,z and the **whole height histogram** as public read-only data. Permit adaptive interleaving of two one-way readers for the bits X and Y. Compute just the integer

    # { i : G[i] > sorted(G)[i] }.

It charges the strict changes for the opposite second restriction, leaving equal-letter edges aside. For height h this asks how many deletions fall strictly before the fixed coordinate C_h = # { i : G[i] < h }. There is an O(D log n)-bit solution with D distinct positive heights. Scan X for the number of tokens before each C_h. On reading Y update each such rank after each deletion, using the pre-deletion rank for the relevant comparison. D is at most sqrt(2n). Can one do this with polylogarithmic space, or force Ω(D) bits when D grows as a power of n, even on one orbit? The column itself need never be emitted. A lower bound on recovering that column would not settle this.

The reason for asking is constructive. [Suffix geometry and the primitive carry family](https://github.com/lmmx/mibz2/blob/435b05265fa4e1a50d683c173c9a736bbae9de53/research/synthesis/suffix/README.md) and [range inversion](https://github.com/lmmx/mibz2/blob/435b05265fa4e1a50d683c173c9a736bbae9de53/research/synthesis/turns/README.md) explain how to force expensive individual replay while retaining a cheap order code. A more general [implicit forest](https://github.com/lmmx/mibz2/tree/435b05265fa4e1a50d683c173c9a736bbae9de53/research/synthesis/forest) obtains the whole second sorted vocabulary without flattening the first incoming column on all 431 blocks. Its range queries nevertheless repeat long descents on the binary family. I am working on composing those paths. An aggregate separation could tell us which information has to survive even a much smaller demand.
