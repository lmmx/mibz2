# Read-only stretches, direction, and the point at which I stopped

There is only **one** uncommitted width. At any strict event the winner stays on its tail and the loser keeps its current width. Only the former needs changing and only the latter could be needed as an interior record. Keep the two tail widths available. At each strict advance publish the loser's width only if it won the preceding strict step. Subtract in the register of the winner. At a tie publish only a dirty survivor, discard a dirty non-survivor. Flush at the end. Induction holds even if a spiral immediately re-exposes the loser. After equality there is no dirty record. Under this rule a change of width in memory can always be paid for alongside an existing closure or at the stop (on the no-hole self step both tails already agree). One bit, the side whose predecessor has already been installed in the hole, suffices if willing to write an already correct width when leaving a tie on the other side. A register implementation can also just store the effective width **beside the new spelling of the loser** every time, moving the write off the path feeding the next comparison. The latter is what the speed candidate does. It changes dependency even when it doesn't reduce store count.

For a repeated strict side the matching and every J stay fixed. With an empty spelling on the winner, concatenation is also the identity. Thus with residuals, strict repeats with silent winners can be **pure reads of the arena**, no deferred spell computation. End flush still charged. src/residual.py compares both orientations against explicit lists, widths and words on the §240 domain with a mixture of empty words and atoms. On real strips the comparison of flipped final order includes widths and word lengths. The letter-for-letter test is in the Rust reader.

| ×1 | §240 orientation | flipped |
|---|---:|---:|
| closures with initial credit | 596158 | 719492 |
| minimum dirty width publications in the rule above | 437607 | 497860 |
| strict events | 1682098 | 1682098 |
| changed words | 1901727 | 1915334 |
| two nonempty operands | 1647746 | 1647746 |
| read-only steps | 242664 | 268226 |
| read-only runs | 116300 | 128941 |
| maximum length | 140 | 140 |

The flex counter is successive switches in the strict-only word with the initial default included. It gives the combinatorial saving if every tie's side could be painted for free. The 453,323 figure is not an implementation. Merely renaming a band cannot change future width comparisons. Flipping does change the direct order: number B directly, reverse multiplication in every concat, keep original x at equality and use J from B to install the other side's forward successor using S. At the hole the direct predecessor is the other tail and its next is zero. This shortens the serial placement chain. The packed bands, codes and bytes are identical.

~~~
python3 -B src/residual.py
python3 -B src/residual.py "$w/strips.dat"
bash src/split_build.sh "$repo" "$w/active" active_patch
taskset -c 0,1 "$w/active" "$w/wiki.bz2" "$w/actual" 1 1 c99 c8 c9 c10 c11 c12 c13 c14
python3 -B src/split_run.py "$w/active" "$w" fresh_active 0,1,2,3,8,9,10,11,12,13,14 12
python3 -B src/split_score.py results/fresh_active_cell{1,4}.txt
~~~

Same scoring as §246, six clusters. 8/9 use registers with conditional discharge, unconditional or switch closure. 10/11 put the side in control flow with or without register persistence (10 writes the winner each time, 11 carries it). 12/13 same in flipped orientation. 14 is the original loop flipped. In ×4, arm 13 placement 14.25 worker ms vs 23.55 for 1, 7.28 for stock. Median endpoint 317.45 vs 334.54 vs 340.27. Reader ratio 13/1 of 0.946 [0.886,1.011], no reliable win. Flat switching in 8/9 remained expensive. These numbers led to using 13 **and** stock as controls for the next screen.

## Another route kept as a counterexample to the dependency argument

Instead of retargeting the one-hop slot to v alone, have it contain the pair (v, J[v]). Give each paired gap two names, its live A label g and a B slot r. Initially identical. If different, r is a dead label. Store the involution g↔r and a common predecessor duplicated at both, packed 16+16. P gives B-label to slot. A closure updates both copies on change of direction. Strict steps leave names fixed including on B, so never retire a bridge. At equality remove the names x and r=P[y]. Write v=mate(r), q=J[r], d=mate(x). When x≠v match v with d, with common predecessor q. If d=x it just became dead, otherwise it was already dead. Rename by copying P[x] to P[y] as before. No search for S and no extra dependent read. A single read at P[y] gives both v and q *even when indirect*. For release use high width bits for the forward link to avoid destroying the involution prematurely. Another possibility, if spending two copies everywhere, is to make the B name the B label directly and pay for the rename at equality. This gives two direct reads.

python3 -B src/twins.py [optional path to strips.dat]. Exhaustive through 610339 events, including placement at each cut. Real counts 196498 of 596158 closure patches to different slots, 249635 retargets and 461973 aliases during release. src/twins.rs is the unfinished Rust reduction sketch of both variants, **no formation, build or speed claim**. I stopped this direction when the owner requested speed over further development of the representation. The clean eager transfer has priority.
