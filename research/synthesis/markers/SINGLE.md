# Fixed order of edits and fixed bag of durations

The [first construction](README.md) reads an arbitrary permutation from 2m deleted-count offsets. The following strengthens it to **m offsets**. The orbit encounters the m count rows in the exact same order on every input. Even the multiset of distances between consecutive edits, including the wrap, is fixed. Matching distances to the visits now carries the entire rank problem.

For fixed m take b of order log(m+1) and the same packets, cells, key K, fixed tags, M, T and primary as in the first construction, before adding delays. Label the deletion of original lane i by its true epoch t=hb+u (packet number h starting at 0, local time u). Let p be its ordinal among the crossing jobs in physical order. These are jobs entering B horizontally, one for each deleted slot.

## Cancel the physical ordinal

[Construction](single.hpp). Use three successive rank sorts, the first from physical order to **true chronological order**, the second to reverse physical order, the last to physical order again. Use X, Y as before, except that Y stops on 11. Z has first stage in F=11, following stages in F=13, pad in F=12 and stop 2. The old W flag 2 is now sent by the LF detour

    5 (7 6)^t 8 (10 9)^(m−1−p) 11 (13 12)^p 2 .

Thus p cancels and the original sort into V is unchanged. Replacing one flag adds **2t+2m+1** symbols including all three exits. The third ordering is important. Removing the p contribution by omitting the restoration would land the arrivals in the wrong slots.

Generating these rank codes does not require knowing which of the m original lanes crosses at epoch t. Crossings are in packets internally solved in physical source order. Sort whole packets by time. Within each packet the first local rank code is already known. Add the total width of still live earlier physical packets to each of its digits. For the second sort take physical packets from last to first and add the width of earlier surviving chronological packets. This time remove items in reverse physical order. If local chronological index u has ordinary restoration rank x, then x counts later physical items with lower time. Its reverse restoration rank is u−x. Recover u in the local packet by selecting on a live mask. The third code simply removes the last item each time. The two trees for packet totals cost O(q log(q+1))=O(m), and each local code O(1) per digit. The implementation counts tree touches.

## Put a marker on the common return

In the old tag sort, L=0 exits from complete tags enter the unlabelled V in physical order. Partition their destination bucket around the contiguous target A[q]. Write 1 for exits to earlier positions, 3 to later ones, and replace each exit into A[q] by an LF path

    0 17 17 17 17 2 .

Shift old nonzero labels up by 3. Put the new F=0 bucket first, L=17 there, then the old column with those replacements, then the four layers at F=17 with L=17 on the first three and 2 on the last. Stable sorting realizes the claimed paths. Give primary to the first slot of F=2, namely the old primary plus m. There is exactly one orbit. Raw length is MT+m(3m+5), final length MT+m(3m+4). Histogram and primary are fixed.

The only adjacent equal letters in text are in 2 17 17 17 17 0. In forward reading, from primary+j the four seventeens occupy exactly rows N−m+j, N−2m+j, N−3m+j, N−4m+j where N is raw length. Next comes count row j. The diagonal is the same single translation on 3m slots throughout. The marker records entry to the next lane. As LF returns in lane order 0→1→…→m−1→0, the forward count rows occur in order 0,m−1,m−2,…,1. The first count has offset 5.

## Read the distances

Between consecutive A[q] visits, lane i makes 2(h+1) tag steps including the crossing and wrap. It acquires the detour and one modified terminal, gaining four delivered bytes at the latter. Its distance is exactly

    Δ(t) = 2T(h+1) + 2t + 2m + 5 .

Each t occurs once. The difference from one increasing offset to the next, wrapping using the fixed final length, names the **preceding LF lane**. For the j-th difference (zero based) this lane is m−1−j. Form

    g = floor(Δ/2) − m − 2 − T = h(T+b) + u .

Division recovers h and u and thus t. Set P[t]=m−1−j. This recovers arbitrary rank deletion given m, b and the m increasing offsets alone. In particular obtaining only the order of marked visits and the bag of lengths independently does not solve placement. In contrast the total emitted length is immediate. The power of an unordered aggregate depends on the action desired by the consumer.

The quadratic length is optimal up to constants for encoding all m! answers in an unlabelled increasing list of m distinct offsets. For final length L there are at most binom(L+1,m) ≤ (e(L+1)/m)^m such lists, while m! ≥ (m/e)^m. This concerns the information in the **output of the query**, not the complexity of an algorithm. A fully paid decoder can avoid making the query at all.

## Evidence

[Checker](single.cpp) in the [replay](replay.sh). The [41,119 cases](single.log) cover all permutations through seven at all widths through the lane count and larger inputs with random or extreme digits. They check the three orders, dense orbit, exact L and F token geometry, projected edits, forward order, output and permutation obtained solely from offset differences. In the [two real compressor controls](single-real.csv), m=314 and b=10. Raw length 897,742, primary 5088 and delivered length 897,428 agree. L runs are 5,413 and 5,423 respectively. Each case makes 608 packet-tree touches in rank-code acquisition. The archive round trips check the actual primary, full stable run lists and CRC.
