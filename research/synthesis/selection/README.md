# Choosing individual definitions without changing the two orders

Independent synthesis · 12 December. [Question before measurement](PLAN.md) · [Counterexample and revision](WITNESS.md) · [Exact optimizer](mesh.hpp) · [Program construction](../complement/README.md)

The two forests apply to **any** set of non-unit heads closed under calls. In the original partition, retain the edges out of chosen definitions only. Deleting other edges splits LF paths into smaller LF paths. Every equal chain is taken in full or left as literals. The unused slots of selected chains are still given by the gaps of the same nested landing construction, now skipping the payments of unchosen parents. An unchosen member is taken at its own L and F positions. It cannot be paid by a chosen proper caller by closure. The landing parent of any chosen chain, if it exists, is chosen by the same argument. This proves the construction without hypothesizing one common width threshold. It does require the call graph, which the scalar rule could have stopped building earlier.

## A size optimum inside this family

Use the first model in the plan. Each retained visit has one packed word with a name and its next rank. Each non-literal exposed name has a private spelling and two u32 fields. Reserve names 0 through 255 for literals. Exclude the fixed mark, counts and alignment. Check the field fit on the resulting programs. Let b count visible spelling bytes and h visible definitions, both excluding literals. Start with n visits. At vertex i of width W, let d be the number of its literals plus the number of its proper calls minus one. Its dW internal joins erase exactly dW visits. Indeed every one is an edge in the original forest, including equal links. Thus

    v = n − sum(selected Wd)
    score = 4v + b + 8h + λ sum(selected d) + η sum(wide gaps)

The last two prices are sensitivity tests. A gap is a surviving interval of a selected name in its landing list, before any spelling merges.

[Cut](flow.hpp). Put chosen x on the source side. Join savings and fees are unary capacities up to an additive constant. Arcs from a caller to its children of prohibitive capacity enforce closure. A head is exposed exactly when selected with at least one unselected parent. Include an unselectable parent for any slot with no proper payer. Give the head one arc of capacity span+8 to a fresh vertex z, then hard arcs from z to each parent. The minimum capacity over z is exactly the required exposure fee. A selected parent pays one contiguous receipt. In each incoming list in offset order, emit the parent selection bit per receipt, inserting zero for any gap. With the own selection bit prepended, each one-to-zero transition is one wide gap, charged by a directed arc. Repeated parents are permitted. Closure prevents a false transition at an unselected head. This gives a min-cut algorithm with linearly many vertices and arcs after receipt sorting.

[All checks](trial.cpp) · [Totals](report.txt) · [Thresholds and time](aggregate.log) · [Block rows](actual.csv). The best uniform cutoff k keeps widths strictly above k. A separate difference-array computation prices every k, incrementing the activation term from the minimum parent width up to but excluding the vertex width, and the gap term on every descending pair in the prepended list.

| λ | η | Best k | Uniform score | k per block | Closed minimum | Visits | Joins |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 0 | 3 | 111,657,839 | 110,402,086 | 95,393,938 | 18,251,173 | 3,985,412 |
| 8 | 0 | 5 | 131,504,087 | 130,837,033 | 123,503,453 | 21,083,766 | 2,825,470 |
| 32 | 0 | 10 | 173,036,762 | 172,849,007 | 170,896,444 | 28,792,512 | 1,447,467 |
| 128 | 0 | 33 | 250,734,954 | 250,675,099 | 250,418,687 | 45,383,085 | 508,902 |
| 8 | 8 | 6 | 137,606,073 | 136,829,011 | 128,817,832 | 21,474,734 | 2,763,706 |

The first row saves 13.59% against a separate best scalar per block. The saving nearly disappears under a large join price. Only the first row is in logical bytes. All 2,155 programs fit u32 links, with every link matched independently, every CRC and every delivered byte checked. Here the verification reader uses separate vectors for dictionary entries. It does not measure real storage or peak construction space. Starting at parsed runs, the one-copy graph preparation alone took 1.75 s, all five optimizations about 10 s and the verifications 15.44 s on this development VM. These are expensive oracles.

[Finite test](tiny.cpp) · [UBSan receipt](tiny.txt) · [First disagreement](first.txt). Enumerating 261,323 closed subsets verifies the cut on 16,541 small graphs for six prices. Separate enumeration of arbitrary choices at individual appearances found 16 disagreements in 66,164 comparisons with gap price zero. In particular on ten rows, exposing the length-three word and spelling another occurrence of its length-two child inline wins 35 to 38. The mistake would be to infer that every name needed **inside** a definition should also receive a directory entry. A related distinction arises when placing selected words inside the final output. A word may be used many times with no independent physical home at all.

Run `bash research/synthesis/selection/replay.sh "$w"` on an absolute [fixture directory](../diagonal/replay.sh). The original complement tests exercise the same two headers without a selection vector.
