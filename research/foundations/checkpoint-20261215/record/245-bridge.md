# The owner's two laws

At 12:34 UTC the owner proposed (i) storing the first dead slot of each path and (ii) classifying closures by direction. I tested these against the §240 literal model in src/bridge_audit.py. Reproduction without the owner's file is below. The separately run attached paired_gap_bridge.py had SHA-256 778e90ee24a5516c10d271c9c487b3809f40cd256b07fc339fd47f3a62376a63, stdout results/owner_bridge.txt.

## Proof, overlap and price

Start with §243's disjoint paths. Replace each nonempty interior by its first vertex d and a single edge from d to the live target v. Put d in the high half of J[v], or zero for empty. The stored P at the other end never has to know about extensions. At a tie consuming B-label y and its incoming address v, discard that path. If x≠v the path ending at x survives, so transfer its d (or x itself for a direct path) to v, overwrite that d's edge to point at v, and copy the raw P[x] to P[y] if renaming. Reading q=J[v] before writing and retaining that low half is essential. If x=v the used path has gone and needs no extension. An old d belonging to the consumed v is dead forever. For a strict B advance, replace P[y] by v and clear the head at v on a hit. The path then cannot be retargeted through a previously retired vertex. This proves by induction the §243 costs split into creations (one extra dependent slot each, eventually read once) and retargets (one extra write each into that original slot, no future extra read per extension). The high bits in each live J are dead before installing forward A links during release. Read and mask the low half, then **replace** the high half. OR is incorrect.

A strict A advance installs h'=x and x'=J[x] after closure, even at h=x. Strict B and ties install h'=v and y'=J[v], except at x=v on a tie where h' is zero. Thus the ignored low half always has the last side's new tail when there is a hole. Crossing sides needs a closure since x≠y there. The initial h is literally the successor of y on A so J[h]=y can be left untouched for an initial B. The dummy needs no write. The Rust implementations may write a disposable dummy slot. This rule counts logically sufficient closures. It is not a lower bound on other representations. Even a cell about to die can be read in that same step and cannot in general be skipped.

## Evidence

Literal replay on all 77,367 instances of §240, every intermediate stop including nonempty suffixes. Simultaneous eager, chain, bridge, repeated-side and spelling checks, checking reconstructed order and all bottom destinations in the literal case. results/bridge_exhaustive.txt. Exactly 610,339 steps, 179,091 dummy, 221,472 repeated closures and **209,776** other closures as reported. A valid initial y saves another 45,402. 188,187 long-chain extra loads become 144,514 creations and 43,673 retargets. The maximum in this family is four redirects. The §243 adversary extends the same bridge arbitrarily often, with one final extra read.

Actual Wikidata ×1 from the named fixture, 233 Open calls using supplied strips, no repeated-block inference. Cross-check against eager and both lazy resolutions on every requested target, including placement. In results/bridge_real.txt the columns before the final histogram are zero-based block in Open order, steps, ties, explicit closures counting a first real hole, creations, retargets, chain loads, peak depth, bounded extra loads before placement. All step counts and final retained widths checked. No wall-time inference from these counts.

* Of 2,668,970 events, 632,144 strict A, 1,049,954 strict B and 986,872 ties. No self. 127 x=v at equality. 596,148 changes with a real hole, 223 free starts on B, 10 A starts and 2,072,589 repeats. Thus **596,158** closures suffice with initial y. 298,079 A runs (186,487 singletons, longest 135) and 298,302 B-or-tie runs (longest 295). The event transition and complete run histograms are in the file.
* Chain loads 986,745, bounded loads 766,877. Of those, 342,351 in reduction and **424,526 of 816,102** in placement. The latter is a serious objection to giving up the inverse. Chain counts by depth:

| phase | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| B strict | 943865 | 80812 | 16454 | 4794 | 1986 | 1183 | 614 | 183 | 24 | 25 | 14 | 0 | 0 | 0 | 0 |
| tie | 750610 | 147432 | 54061 | 22189 | 7517 | 2902 | 1303 | 512 | 187 | 66 | 48 | 40 | 4 | 0 | 1 |
| release | 391576 | 404344 | 12599 | 4115 | 1840 | 1169 | 327 | 76 | 27 | 6 | 21 | 1 | 1 | 0 | 0 |

Treating four consecutive 16-byte ids as one aligned cache line, assuming the records of x,y,v are already touched, S[x]'s partner write is outside this set on 661,450 nondegenerate ties. The bridge target write is outside on 218,839. This is an address proxy only. It excludes the other updates and does not measure cache misses.

~~~
repo=$(git rev-parse --show-toplevel)
# w a fresh absolute scratch path with wiki.bz2 and its bzip2 -dc output named actual
sed 's/hole_patch/dump_gap/' src/hole_build.sh > "$w/dump.sh"
bash "$w/dump.sh" "$repo" base "$w/strips"
test ! -e "$w/strips.dat"
taskset -c 0,1 env STRIP_OUT="$w/strips.dat" "$w/strips" "$w/wiki.bz2" "$w/actual" 1 1
sha256sum "$w/strips.dat"
python3 -B src/bridge_audit.py | cmp - results/bridge_exhaustive.txt
python3 -B src/bridge_audit.py "$w/strips.dat" | cmp - results/bridge_real.txt
~~~

Trace little-endian SHA-256 73115d0e80ea441e0c037a3ef9f8819d47ca9a7c56710e43f310ac27363f2b65, 12,322,656 bytes. Only to reproduce these counts. The decoder experiments start from the compressed file and form the actual strips and gaps themselves.
