# Do these gaps survive contact with a real consumer?

11:57–12:12 UTC. The control is default Rust Open out-scratch-flat, same src tree 9747fed2cff1fe6110ac5ec6b416f1c0be1de68d through 1978a8410. Stock narrow storage already uses 16 bytes/node. The new invariant doesn't make a 16-byte object smaller. It reduces the number of mutable fields the computation needs. One slot is J, one packs S and its inverse into 16-bit halves, one holds width, one holds word handle. This fits the same scratch arena (a 4 ns header and 8 times most, most = 3ns+3). The new form takes an extra four words and ns temporary label ids out of those last 8 most words. The prefix used for node sealing and suffix available for dedup have exactly the old sizes. No second persistent allocation.

Number real A-bands from 1 in order and append the gaps found from B as the *prefix* of A logically, storing them last physically. If x is the number before adding those gaps, t the total, set J[x+1]=0, J[1]=t when x<t. Otherwise J[i]=i−1 everywhere. As we see successors p→b on B, form S[p+1]=b and T[b]=p+1. Initially the prefix of B is formed from A's gaps, then the image-order stream supplies B. Pair the fictitious y→0 at the end. If x<t move S[1] to x+1 and S[t+1] to 1, repairing T. The image that had been at x+1 under the provisional labelling represents the successor of x on B, and is parked at h, replacing 0 if x≠y. No further binding pass. Zero and the provisional trailing gap are safe sentinel addresses. Slots along the second sweep can already have their S part populated when their width becomes known.

At termination follow B backwards from y, decrementing the known sum to assign each node's bottom position. Start the forward A successor for this y at h (0 if both tails coincide). On crossing the gap g=T[y], if g≠h visit J[g] next and its forward A successor is g. At g=h visit x next and its A successor is zero. These observations recover the entire forward view of A **as part of bottom placement**. They use the high half of J. The packed matching at the node just visited now becomes its destination. The last successor observed is A's starting label. Feed the original stock band/dictionary sealer. No node's forward A link was maintained during reduction.

Here ties keep y, whereas production FlatSliceElim keeps x by inserting x and cutting y. This is a renaming of the same band. In both, x=y drops a common tail. We process only the certified non-spiral case. The width cap 32768, tape exhaustion or an index bound failure return None before sealing and the original inline-short fallback runs on the untouched header. The guard most>65533 is conservative. Wide stock takes its old path. As written the new code uses as_chunks_mut, so a port to the crate's Rust 1.80 MSRV needs a different safe slice view. No production changes.

## Observations

VM only. No claimed primary gain. One copy of the pinned input. Rust 1.90.0 release flags in src/hole_build.sh. In a one-worker decode constrained with its caller to CPU 2, compare all 233 stock narrow calls with independent new ones, copying the same header. Equal cursors, bands (packed placement and code), inline bytes, lengths, spelling and counts. All admitted with 755021 strips, n=209697662, 1802974 nodes, 2668970 steps and 26567581 retained rows. The real downstream consumer used stock, checked through all 209700196 bytes including the other 198 blocks. A separate substituted build actually passed the paired-gap result into the consumer and verified full output with two workers.

Exploratory hot trial within that comparison, sums of per-block medians of 6 alternating rounds of 4 replays apiece, restoring the input before each and timing the endpoint through sealing. 75.490 ms vs 70.170 ms, new/control 0.92953, 215/233 favourable blocks. Neither independent machine samples nor a test of paid time. Concurrent compilation possible. The first attempt (results/hole_replay_bug.txt) reused an already consumed input. Dedup overwrites pieces of the header! The result was a panic in stock. A reader that recovers workers can still emit exact bytes despite missing diagnostic work. Hence explicit admission and count guards in all later runs.

Full temporary library suite, with pinned Rust 1.99.1, 250 passed, 6 ignored. Reconstructed minimal development manifest (bzip2 0.4.4 static, test features restricted). At 1.90.0, 249 passed, 6 ignored, 1 topology test failed (five physical cores with a quota of four). Explicit affinity 0-3 fixed this exact test and is used on the 1.99.1 run. No assertion weakened. This tests the library's real error paths, not a proof for every damaged stream.

~~~
repo=$(git rev-parse --show-toplevel)
# Set w to a scratch folder with wiki.bz2 and actual (bzip2 -dc output).
bash src/hole_build.sh "$repo" local "$w/local"
taskset -c 2 "$w/local" "$w/wiki.bz2" "$w/actual" 1 1 2>"$w/profile"
python3 -B src/hole_check.py "$w/profile"
bash src/hole_build.sh "$repo" hole "$w/substitute"
taskset -c 1-3 "$w/substitute" "$w/wiki.bz2" "$w/actual" 1 2
RUSTUP_TOOLCHAIN=1.99.1 bash src/hole_build.sh "$repo" tests "$w/libtest"
taskset -c 0-3 "$w/libtest" --test-threads=3
~~~

Separate investigation decoder-composition--paired-gap-endpoint has been acquired for the physical test. It prices real single-worker calls, with no hot replay, and a separate uninstrumented full ×4 comparison. Its deciding machine evidence is outstanding. The release run has queue priority.
