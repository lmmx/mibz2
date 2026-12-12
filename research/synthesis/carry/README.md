# The last address already requires the classes of every arrival

[Motivation](PLAN.md) · [D's timing](https://github.com/lmmx/mibz2/commit/5bafdc2c1) · [II's action](https://github.com/lmmx/mibz2/commit/5a8f36691) · [Earlier state theorem](../quotient/README.md)

A high operand sees h bits A from a genuine Huffman boundary. A low operand sees k following bits B. Both addresses can be issued independently. The next position is the last complete code boundary in AB, stopping at the first end code. A report may also require the count of completed leaves and an end flag. Assume a fixed complete binary prefix tree with at least two leaves, immediate restart on all ordinary leaves, exactly one terminal leaf and no selector change **inside this proposed action**. A scanner has to check the budget or shorten the result. Nothing in the claims assumes the leaf positions inside the window were given.

## A finite observable with a stronger consequence

For fixed A let the response be the function of **all** k-bit B returning only the last boundary. The coarsest possible class identifier from A that allows correct recovery with B groups exactly equal response rows. Equality is necessary by choosing a distinguishing B and sufficient by using a representative. This applies to independent table reads where only one operand can reveal A. With r shared high bits, apply the same proof separately within each of their values. Arbitrary encodings and arbitrary subsequent computation are allowed.

**Equal last-address rows imply equal sets of all low-byte boundary positions, for each B.** This includes the case of unequal sets of earlier high-byte boundaries. For suppose the first different low event occurs at j. Follow that prefix. If one stream has stopped, it can never catch up to a different last position. Otherwise the side which just finished is at root and the other is strictly inside a word. Choose a longest code of the whole tree for the restarted side. The other must complete strictly before it. At that earlier event either a terminal separates the answers permanently, or the roles have reversed. Start another longest word on the newly restarted side. Truncate at the required k. There is no future simultaneous event along this constructed continuation. This contradicts equality on all B. The argument works for noncanonical trees too.

Thus the low clock increment costs **zero additional high classes**. Use the same response-table index and the already known high count. If an end flag is needed include it in the comparison. The flag alone also carries information. Knowing the Boolean function of every k-bit continuation locates the exact terminal events within the low part starting from a live high state. The shortest prefix forcing termination is precisely its occurrence since from any internal prefix one can choose a nonterminal leaf and repeat. For an ordinary completion at j≤k−ℓ, append the unique ℓ-bit end code after that prefix. A terminal precisely at j+ℓ is possible iff there was a boundary at j and the parser was still live. A termination on the previous boundary is already known. **The flag response alone therefore forces every event through k−ℓ.** For k at least ℓ plus maximum residual height this determines the entire first-leaf shape. These are statements about functions on possible suffixes. A single realized flag or width does not provide all these answers.

Two live high states agree for last address and end iff their residual subtrees truncated at k are identical, counting ordinary and terminal leaves separately, and their prior last addresses agree if some low suffix can remain unfinished. Necessity follows from the first possible low event and its kind. If one side ends there and the other restarts, extend the latter without end. Sufficiency follows from simultaneous arrival and common restart. Two already stopped histories need only agree on their last position. They cannot merge with a live one under this contract.

## The same operands can deliver different letters

Given an exact class, fix a low key. If any leaf completes there, only the **first** such leaf can differ across the high states. All later positions and actual symbols coincide after restart. In a canonical tree there is a uniform correction even to that first leaf. Order the leaves lexicographically by codeword. In the residual subtree of the high state store the first global ordinal. All completed leaves of the truncated tree precede the uncompleted subtrees because code length is nondecreasing in lexical order. Thus the rank in that subtree of a first completed low leaf depends only on the truncated tree and low key. Add the two ordinals and read the canonical list once. Every other low value is already common. The high prefix also has its own completed symbols. One cannot reuse them across these classes.

[Exhaustion](prove.cpp), [totals](proof.txt). Every ordered full tree with two to eight leaves and every choice of terminal, all internal state pairs, k=1 through eight (ten for up to six leaves). 4,706 trees, 717,516 comparisons. Check all implications, including the exact truncated-shape test. [Counterexamples](example.cpp). Two lengths 3 then twelve lengths 4, end last, h=2. High 00 and 01 both have zero end function at k=4 although their first low completions are at 1 and 2. At k=5 they separate. The ℓ-bit delay can be necessary.

The other example is a valid canonical vector of sixteen lengths 6 followed by 96 lengths 7, end last. At h=k=8 use high bytes 0 and 1. Both always have two completions and no end. Final positions 12 and 13 respectively. Keeping only the count and end function can lose the exact address. Allowing an additive offset to the address can also reduce class requirements.

## Pinned census

[Implementation](cross.hpp) · [Driver](census.cpp) · [All 12,848 cases](census.csv) · [Totals](census.txt). Use the 1,606 active tables in the 431 real block headers. The full decoded reference identifies the active tables and weights. The classes themselves use all high and low keys, including ones never encountered. Low k=8. The immediate load has to observe the end flag here.

| High bits | Absolute width, count, end, max classes | Width and end with high count aside, max | Bit-weighted median | Max with last two high bits also given to low | Max with last four |
|---|---:|---:|---:|---:|---:|
| 6 | 37 | 19 | 10 | 12 | 4 |
| 8 | 73 | 23 | 14 | 14 | 10 |
| 10 | 116 | 26 | 18 | 17 | 12 |
| 12 | 166 | 28 | 20 | 19 | 15 |

The program normalizes a count offset by subtracting the response at B=0. For exact width and end this is equivalent to subtracting the count already in A, by the first theorem. The corresponding addition of the low mask makes **no** change in all 12,848 cases. On these tables even allowing offsets on both quantities or dropping the width entirely with a count offset gives the same class counts. The example above shows why that further coincidence is empirical. Dropping just the end observation sometimes does change the width classes. Additional context results in the CSV concern low tables addressed with a copy of the last r high bits. This can reduce the necessary arity at the price of more rows.

[Payload reconstruction](payload.cpp) tested **all** internal states, including 86,923 nonrepresentative states whose depths differ from their representatives. Of 32,884,736 state-byte combinations, 23,651,072 inherit a different representative. All those first letters differ and require the correction. The remaining **38,429,505** low completions can stay in the representative's order unchanged. This is a count over possible inputs. The [next test](../two_reads/PLAN.md) asks how to exploit it on the actual bitstream without another expensive delivery.

Run `bash research/synthesis/carry/replay.sh "$scratch" "$data"` with absolute directories and [pinned data](../diagonal/replay.sh).
