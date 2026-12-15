# §152 · A measurement of power, before locality

Take any real complete Huffman table on the pin and a strict partial parser. Ordinary moves terminate a word and return to the root. All digits and EOB are **forbidden**. Consider all sets of five distinct nonfailed states. A bit can be read jointly if all five survive and remain distinct. It induces a permutation between the two sets numbered in increasing prefix order. A word returning to the original set is thus a permutation of five positions. One need not know anything about dictionary values or pay even a single run digit.

### Complete finite test for this property

On any closed path in this graph, every state in an encountered five-set is a suffix of its longest member. Just go around until there have been at least W transitions through the prefix trie, W its maximum length. Each member now represents some suffix of the same bit string. Thus enumerate every proper prefix u, add any four shorter proper prefixes that are suffixes of u, and try both bits. The number of vertices is at most $(\sigma-1)\binom{W-1}4$ for a complete prefix code on $\sigma$ symbols. The much smaller actual counts matter here.

For each nontrivial strongly connected component take a representative containing the root (there must be one, since every state completes often). Compute paths out and back, labelled $P_i,Q_i$. For each internal edge e of label S from i to j adjoin $P_i S Q_j$ to generators under composition in reading order. This gives exactly the closed-word group. The generated semigroup with the identity is a group by finiteness. Every $P_j Q_j$ is included via the last edge of a chosen outward tree path. Thus $P_i S P_j^{-1}$ is in the group for every edge, and they telescope along any closed path at the representative. Other vertices in the component have conjugate groups.

### The pin

phase_groups.hpp, phase_groups.cpp and phase_groups.csv. Enumerated 6,194,332 sets over the 1,606 referenced tables. The maximum group order at a table if nonempty was 1,2,4,5,6,8,10,12,60,120 at respectively 865,65,38,198,81,2,2,1,5,126 tables. For 223 there was no cyclic component. **131 tables admit at least the entire alternating group**, serving 2,482,506 actual entropy symbols. All 131 had just one such component each, 6,143 vertices altogether. If allowing digits as ordinary transitions (ignoring every demand limit) this becomes 142 tables serving 2,552,641 symbols. Compare phase_groups_any.csv. Both censuses match under ASan and UBSan.

Independent of the completeness of the enumeration, the rows give constructive witnesses. Each prefix is its binary representation with an extra initial one interpreted as an integer. Start on the five prefixes supplied for a table. Strings x,y are bit words. Each returns the set, permutes by a five-cycle and the powers of one do not include the other. The group of 60 is also checked by closure. For example at block 263, table 3, a large block, use prefixes empty, 1, 11, 111 and 0111. The words 111111010111 and 111111111100111 permute them by (4,2,0,1,3) and (1,2,3,4,0) in image notation. Both have completion counts (1,1,1,1,2). These are **invented inputs** to that actual table. No claim that the recorded file uses these histories or that long repeated copies satisfy the single-orbit condition.

## §153 · Simultaneous control of bits, end and demand

Given an actual pair X,Y of recurrent ordinary-only words in §152 whose permutations generate $A_5$, the boundary question for that one table with unlimited capacity is $\mathrm{NC}^1$-complete, even with a common known final size, symbol count and bit extent. This is a **syntax** question. No LF, MTF label or CRC observation is implied.

The equivalence class of identity under the relation "implementable by words with identical multiplicities of X and Y" is all of $A_5$. More explicitly relate two group elements if some two monoid words have the same letter counts and evaluate to those elements. This relation is reflexive and symmetric. It is compatible with multiplication on either side. It is transitive. Given a pair for g,h and another for h,k, concatenate either first word, a fixed realization of $h^{-1}$, then the corresponding second word. The two joint words have equal counts and evaluate to g,k. The quotient is an abelian group since XY and YX are identified. The alternating group on five points has no nontrivial abelian quotient. One justification is that all its 3-cycles are conjugate to one another and their inverses within the group. Thus their common image has order dividing both 2 and 3, and 3-cycles generate the group.

Represent each conditional instruction of a width-five program by a pair of such monoid words. Equal multiplicities make the raw bit addresses a projection. We can even arrange one common template for all 60 choices. Concatenate the pairs identity versus g for each g, using the nonidentity member in just the requested slot. This gives fixed counts and lengths across choices. Begin on the empty prefix. Depending on the Boolean result, end either on the empty prefix or on a nonempty one by the five-cycle alternative of Barrington's theorem. Ask if this bit is a boundary.

Append the reverse of the chosen monoid word replacing each letter X by $X^4$ and Y by $Y^4$. This restores the parser to the empty prefix and now EOB is available. The path through each original X followed eventually by its inverse, after the intervening path has been undone, completes exactly the **sum of the five move counts of X**, independently of which prefix entered, since the five applications visit all five states. Likewise for Y. By induction on this nesting the whole token count is the same on every choice, and every non-end token is an ordinary move contributing one unit of demand. Selector bits can be fixed in the scaled model. There is no need to place the query at a selector change. Finite automaton composition by a balanced product supplies the matching upper inclusion.

## §154 · Disagreement on the observed bit tape

Take maximal true stretches in one table, excluding EOB and all headers. For every window start with **any proper prefix state** allowed, advance on the actual bits allowing all non-EOB completions, ignoring digit costs. Equal surviving states are one alternative for the future. This counts states of the code trie. It says nothing about how many **word indices** or lengths could be attached to that state. For the special recurrent components in §152 record windows entirely traversable within one such component without digits, with and without requiring the real code state at the start to be among the five. Also run with digits allowed.

phase_windows.cpp. Keep ages indexed by state. On a bit set the age of a state to the maximum over one plus its predecessors' ages or 0 if there are none. Zero can start afresh at every position. The age is exactly the length of the longest suffix admitting that state from an arbitrary start. Every shorter length works by restricting the successful path. Hence the jth largest age counts **all** start bits for this endpoint that still permit j simultaneous distinct states. Use the same recurrence on the five-sets, restricting the edges to those within the chosen components. When requiring the true state, permit restart at zero only for sets containing it, marking missing trajectories separately. Shortening still works along the entire true path. A sample of 16,522 suffixes checked independently by trying every individual initial prefix.

93,632,159 non-end data bits, 189,114 stretches. Selected counts from phase_windows.txt. Every number is a count of windows at the given length. All suffix tests from a cold start.

bits | windows | ≥2 states | ≥3 | ≥4 | ≥5 | large group, moves only | also contains truth
---:|---:|---:|---:|---:|---:|---:|---:
8 | 92,308,396 | 84,003,213 | 65,194,774 | 44,716,326 | 13,799,621 | 1,114,039 | 151,337
16 | 90,795,685 | 64,248,353 | 29,992,666 | 9,915,498 | 152,166 | 13,406 | 3,372
24 | 89,283,166 | 47,770,718 | 15,909,720 | 3,602,323 | 4,233 | 452 | 155
32 | 87,770,878 | 36,465,975 | 9,413,129 | 1,511,570 | 985 | 22 | 5
40 | 86,258,814 | 28,511,247 | 5,790,021 | 664,075 | 694 | 0 | 0
64 | 81,723,735 | 14,812,018 | 1,452,088 | 66,226 | 420 | 0 | 0
256 | 52,268,561 | 481,347 | 434 | 211 | 25 | 0 | 0
512 | 35,875,509 | 130,571 | 0 | 0 | 0 | 0 | 0

Maximum surviving lengths for j=2,3,4,5 are respectively 5,566, 466, 421 and 280 bits. All the last three maxima occur at the small block 358 under the **fixed-length five-bit code**. Long disagreement can have a very simple cause. Maximum length in a large-group component is 39, or 36 requiring the true path. The lengths remain 39 and 36 even if allowing digits and taking the enlarged groups. This test for large groups is restricted to five-state sets. It cannot exclude complexity from groups acting on more positions or varying selector choices.

The key experimental clue for me is the abrupt drop from four to five. A 32-bit history leaves 36.5M ambiguities but only **985** opportunities for more than four positions. Why keep asking about reaching consensus? A different solution would *carry* the smaller disagreement using operations that can express the whole class economically.
