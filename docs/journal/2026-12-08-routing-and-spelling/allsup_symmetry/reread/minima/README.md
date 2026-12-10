# Local minima as conjugating labels

Allsup, §4.1 (printed pp. 40–42) and §4.2 (pp. 43–45) distinguish the permutation's action from the names used to code its cycles. The finite operation used here is conjugation. Neither the nonstandard conjugacy criterion nor an orbit ordering is needed. The local labels, algorithm and test are new deductions here.

Let f be the retained permutation and h its complete word codes. For width d, give rank x the key (a,j), where a is the smallest rank in its next d visits **including x** and j is the first offset where that minimum occurs. Then x = f⁻ʲ(a). Thus the keys are unique. Let J be their rank in lexicographic order. Wire J(x) to J(f(x)) with h(x) and carry the primary and all 16 anchor IDs through J. Induction preserves the exact visits, words, segment ends and scheduling, including the original anchor assignment. This changes only edge addresses. Each group with a common minimum is consecutive in the new array.

**No comparison sort or text-position array is required.** On a cycle of size at least d, fix a candidate minimum a. Let L and R denote the distances backward and forward to the first strictly smaller label, capped at d. The preceding j steps must avoid any smaller label, so j < L. The remaining d−1−j steps must similarly satisfy d−1−j < R. Thus the nonempty group consists exactly of offsets d−R through L−1. Scan a in rank order and assign the next consecutive labels to those offsets, following the inverse. This proof concerns each admitted single cycle. On shorter cycles cap the search also at a return to a. The direct key definition with earliest offset remains injective even then.

This gives a separate form of locality from sorted text. For each nonempty group the outgoing link decreases j by one unless j is the group's first offset. All but one visit per group therefore has its successor in the preceding slot. Internal steps crossing a line boundary can still miss. Rankings far away along the cycle are never needed to define a key.

## Six restored Rust graphs

[windows.cpp](windows.cpp) checks the labels against direct forward windows, checks every emitted byte against the original graph and replays the four-lane issue order on the mapped addresses. [windows.csv](windows.csv) records each block. The Rust export already verified the original graphs against backwards LF. A cold 1,024-set 4-way LRU tracks only 64-byte edge lines at four bytes per entry, base aligned. All arms issue 896,367 accesses, including 192 tag updates, 262,743 productive groups and 535 control groups. No dictionary, slab or constructor traffic is simulated. A hit here need not save a cycle.

| d | Compact fills | Of which refills | Same-line transitions | Neighbour reads | Inverse reads to assign |
|---:|---:|---:|---:|---:|---:|
| 1 | 332,819 | 276,853 | 222 | 0 | 0 |
| 2 | 233,179 | 177,213 | 272,913 | 1,790,782 | 442,929 |
| 3 | 183,946 | 127,980 | 409,094 | 2,686,173 | 665,852 |
| 4 | 153,895 | 97,929 | 493,467 | 3,291,495 | 804,448 |
| 8 | 106,710 | 50,744 | 645,963 | 4,672,871 | 1,055,137 |
| 16 | 80,101 | 24,135 | 735,197 | 6,004,118 | 1,132,120 |
| 32 | 68,135 | 12,169 | 771,490 | 7,455,313 | 1,326,132 |
| 64 | 60,622 | 4,656 | 812,896 | 8,939,102 | 1,297,831 |

**Cost warning.** Width eight removes 226,109 modelled edge fills, yet this builder uses 5,728,008 indexed reads just for finding the extents and assigning names. It additionally needs the inverse, output map, a scatter of rewritten edges and translations at both ends. Charging these accesses at one miss apiece would be wrong. Even 1 extra fill per 25.3 of those reads spends the saving before the other costs. The result is an opportunity screen for acquiring labels cheaply during construction. It gives no gain for a decoder that computes them afterward.

The noncompact control uses d×a+j directly with holes. It avoids the need for a prefix but adds address bits and space. At d=8, 157,802 simulated fills would require as many as 32 payload bits, leaving no anchor bit in the shipped 32-bit representation. The checker simulates that arm as a hypothetical four-byte link with separate tag semantics. It is infeasible as-is on affected blocks. All compact cases fit at most 29 payload bits.

After exporting the graphs, run in this directory with the graph directory in `$dumps`.

```sh
work="$(mktemp -d)"
g++ -O3 -std=c++17 windows.cpp -o "$work/windows"
"$work/windows" "$dumps" > "$work/windows.csv"
cmp windows.csv "$work/windows.csv"
```
