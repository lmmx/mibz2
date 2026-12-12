# §143 · What can a word of raw bits do?

Separate observations about two finite state processes. Fix an arbitrary pair of nonempty prefix-free codewords A,B. The table need not be canonical. A natural unit for an instruction to change demand and feed the stack is a **whole streak of digits**. Given the starting bit, read w raw bits of a single table. Stop at a mismatch, table boundary or partial word. Can we recover all digit boundaries and choices in a bounded number of ordinary word operations independent of w, *without* tables of size exponential in w?

**Yes**, for every fixed pair. In fact take any fixed deterministic partial state machine in which *at most one state offers a choice of outgoing bit*. Compute every transition up to rejection in O(1) word operations (constants depend on the machine), using just bitwise logic, shifts, addition or subtraction and periodic masks. A mask has one bit per time. No lookup table growing with w is needed. For the pair take the prefix trie with both leaves returning to the root. Shared prefixes pose no difficulty. Only one vertex forks. This is a statement in the variable word-width model. It is not an instruction count for w=64.

### Proof by persistent ambiguity

Use bit zero for the earliest position. In a product machine take ordered pairs of **distinct** live states. Keep only transitions reading the same bit and arriving again at two distinct live states. Each pair has at most one outgoing edge. Write P for the number of pairs. After any P transitions in this graph we are on a cycle, including the ordered lift. P=0 is trivial.

Let $K=P+1$. Just before reading position i consider the set $C_i$ of all possible states reached by parsing just the preceding K bits from *any* state. For the first K positions use the actual available prefix from the given initial state. Compute these sets on **all positions in parallel**, by K finite-state updates on masks with shifted input. Positions before K can also be handled literally. An empty set is conclusive failure by this point. A singleton gives the answer whenever live.

Consider a maximal interval on which $|C_i|\ge2$. At the first position, compute the incoming state from the preceding singleton and bit. If unavailable pick an arbitrary hypothesis, as failure has already occurred. For every two distinct members of the set the bits which brought them here have traversed the distinct-pair graph throughout, since meeting is irrevocable. So they lie on a directed cycle.

Here is why one chosen pair can continue throughout the ambiguous interval. For any two consecutive positions i,i+1 in it, take the superset D of $C_i$ obtained by using just the last K−1 preceding bits. Every distinct pair in D sits on a cycle. All pairs use **the same outgoing bit**. In a set of size two this holds immediately. In a larger set all but at most one member have only one possible bit, and all pairs have a joint continuation. The actual next bit takes D to $C_{i+1}$, so some pair continues and it must be that bit. Hence **all** pairs in $C_i$ continue. In particular the chosen pair cycles through a fixed periodic succession of states at every position in the interval, stopped at its right edge.

At each interval start choose a companion to the live state by fixed priority and record the ordered pair and start index modulo its cycle length. These are a constant set of types. For each type fill its interval in parallel. If H is the mask of ambiguous positions and S the starts of this type, $(H+S)\mathbin{\rm xor}H$ intersected with H marks exactly these intervals, by the ripple of a carry until the next zero. Intersect with fixed residue-class masks to obtain all desired states. Masks can be built by division, or precomputed once per machine and width. All arbitrary choices after rejection are harmless. Inspect outgoing edges of the claimed states and mark every missing transition. The **first** missing transition is the real first mismatch by the live-prefix proof. Truncate by subtraction from its low bit, handling the no-failure case. Mark the completed A's and B's separately. A final partial path from the root contributes no completion.

Use a select if the selector stops the parse after a given number of completions. With k completed digits, bit extraction at the completion mask yields their binary payload V, **earliest at the low end**. The action on an unfinished run of current increment factor f is exactly
$$
   (m,f)\longmapsto(m+f(2^k-1+V),\ f2^k).
$$
A bounded number of extra bits, or rejection at the block limit, accounts for overflow. Counting completions, selecting, collecting them or converting to an integer can require stronger primitives than computing the masks.

### Two cheap specializations

For 0 and 10, find the first adjacent ones, and take the zeros up to there. These are exactly the completion mask (exclude any isolated final one with no zero). Collect the bits immediately preceding those zeros, with zero to the left of the slice, to distinguish which digit. For 00 and 01, find the first one at an even index. Take completions at the preceding odd indices, distinguishing by their own bits. A missing final odd bit is omitted. These two rules cover 9,747,145 symbols of which 5,947,759 are digits, accounting for 161,646,182 positions. This includes carried exponents. The count does not mean that 77% of the work can be bypassed. An unknown earlier word boundary, differing table or ordinary move can still end each use very quickly.

## §151 · What a word recovers on the pin

onefork.hpp implements the symbolic mask calculation. Shorten P to the maximum number of transitions from any distinct-state pair to a cycle or death, counting the last bit that kills the pair. Ordered lifts, period masks, one carry for each active phase type. The inputs and predicate masks are 64-bit. Repetition counts can depend on the codebook. test_onefork.cpp, test_onefork.txt. Every pair of prefix-free bit words up to four bits each on every slice of length 1 through 9 from every internal state. Extra cases including seeded lengths up to 20 each, repeated traces following each cycle, faults inside those traces and ordinary valid concatenations. 4,141,610 checks on 4,737 pair instances, 16,651 ambiguity cycles, longest 38, largest window 39. Every completion bit, type, acceptance length and terminal state matched a direct simulation. 78,249 checks included one of the two short specializations. ASan and UBSan match.

phase_words.cpp and phase_words.txt. Given the actual header, parse again from the **raw data bits** through the emitting MTF stack, including all size and group crossings, and check every compressed position reached, every symbol, increment and completed run against the independent observations. Stay in the same table for consecutive selectors of the same table. Use 56 bits from a word for a digit action, clipping to the table boundary. Test its first bit string against the two supplied codewords. On a miss use one table lookup for an ordinary symbol or end. The two special cases are used when applicable and also compared with the general masks.

codes | symbols | digits | packed digit actions | of which singles | ordinary lookups incl EOB | digit row demand
:---|---:|---:|---:|---:|---:|---:
0 and 10 | 3,595,992 | 2,612,831 | 757,786 | 154,743 | 983,161 | 100,966,756
00 and 01 | 6,151,153 | 3,334,928 | 1,391,859 | 575,175 | 2,816,225 | 56,880,250
other | 15,232,154 | 3,883,024 | 2,186,652 | 1,400,518 | 11,349,130 | 36,711,466

Thus 431 blocks, 15,148,086 runs. The 24,979,299 symbol positions reduce to 19,484,813 action starts, including 4,336,297 digit actions. 45,078 carry the exponent from an earlier action. 2,130,436 operate on just one digit, and there are still 15,148,516 ordinary lookups. Even the save of 5,494,486 *iterations* ignores the front predicate, clipping and mask costs. Running the general solution at each true digit action takes 10,101,240 stages updating all internal-state masks. Though the theory works, this does not recommend replacing the paid parser.
