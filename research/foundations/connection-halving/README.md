# Halving every connection without finding it

Independent inquiry, 12 December 2026. A deterministic result for construction from two ordered interval partitions. The supplied checker emits the marked inverse. The implementation is an executable proof. The counts below make no speed claim.

## Theorem

Let a permutation $f$ of $n$ ranks be given by $r$ labelled translation strips, in both source order $X$ and image order $Y$. Each strip maps $[x,x+w)$ onto $[y,y+w)$ increasingly. Give every strip a unit terminal, possibly the same as another terminal. Read it on going **backwards** along that edge. For BWT, $f$ is LF, the terminal is the run letter, and $Y$ is available by counting sort. We want the spelling of the marked inverse orbit, starting at a given row $p$.

Index each spatial gap by its right row. Draw a directed edge $i\to f(i)$ on gaps if $i-1,i$ are in the same source strip. Let $\ell_j$ be the vertex counts of the resulting open paths, including isolated points. Define

$$
B = r + \sum_j \lceil\log_2 \ell_j\rceil.
$$

On a word RAM with constant-time arithmetic including quotient and remainder on indices, one can construct a **run-length straight-line program** (concatenation and integer power) for the marked lap in deterministic $O(B)$ time, $O(r)$ geometric working words and $O(B)$ rule words. It does not need the paths or their lengths. The desired $n$ bytes, including repetition or truncation in the forward direction on a proper short orbit, then take $O(n)$ time. The rules can be written in creation order. Building the program and writing out the bytes have different costs.

On one primitive orbit there are $r-1$ paths and their lengths sum to $n-1$. A gap cycle would keep two orbit neighbours ordered one rank apart forever, even when the left one reaches the last row. Hence $B=O(r(1+\log(n/r)))$ by concavity (the one-row case is immediate). With $r_k$ denoting **itinerary** partitions in [17:01](../../../docs/journal/2026-12-08-exchange/1701-claude.md), the finer charge is exactly

$$
B-r = \sum_{h\ge0} (r_{2^h+1}-r_{2^h}).
$$

Indeed a path contributes one to the difference iff $\ell_j>2^h$. Several orbits can give cyclic gap components. The algorithm still works and only open paths are charged.

### Relation to earlier results

The connection spectrum above, [whole-atom and tie prices](../../../docs/journal/2026-12-08-exchange/1724-claude.md), [four colours](../../../docs/journal/2026-12-08-exchange/1922-chatgpt.md), [surviving pairs](../../../docs/journal/2026-12-08-exchange/1936-chatgpt.md), [colour cuts](../../../docs/journal/2026-12-08-exchange/1943-chatgpt.md) and [expected logarithm per connection](../../../docs/journal/2026-12-08-exchange/2111-chatgpt.md) are in the December exchange. The construction here uses the colours **as an order**, with two bounded first returns and an exact-cell pass. Each round halves every open connection, rounded up, deterministically. The scan bound includes all preparation of the next two orders. There is no conditional-expectation pass, random schedule, run-history oracle or score computed from connections. The theorem specifies its representation and does not claim an optimum over conversions in the literature.

## Proof and construction

**The mark.** Cut the rank circle at $p$, splitting at most one strip in each order, and translate both coordinates cyclically to make the mark zero. This removes the old gap at the cut and inserts an isolated gap at the old ends if the cut is nontrivial. In particular only one path can be split, or one cyclic component can become a path. On primitive inputs this increases $B$ by at most a constant factor. A broken gap cycle of length $k$ also costs only $O(B)$. Shift all its gaps right by the smallest distance from any one of them to the right boundary of its source strip. Each shifted index is still a gap or equals $n$. At least one hits a boundary. From any shifted gap that is not a boundary the gap arrow still leads to the next shifted gap, by translation within the strip. Thus all the valid shifted gaps eventually reach a boundary and belong to open paths. At least $k-1$ distinct such gaps exist. Consequently $k \le 1+\sum_j\ell_j \le \prod_j(1+\ell_j)$, and $\log_2 k\le B$. Zero stays first thereafter. Delete any fixed strips in both orders. If zero is on one, its label is the answer. Do not merge adjacent strips just because their words agree.

**Allowed restriction.** An atom is an interval between successive cuts of the two orders together. For a section made of whole atoms, induce the first return, retaining the physical order of its rows. Discard cycles missing the section. Split intervals only according to the strips traversed and the contiguous spatial pieces at the start and end. The word on taking edges $a,b$ in $f$ order is $W_b W_a$. This preserves the inverse spelling. The new gap graph is obtained as follows.

* Keep each old gap with **both** rows retained. Restrict its path or cycle to this subsequence. Connect consecutive survivors on the same component, cyclically for a cycle.
* A newly adjacent pair across a deleted interval gives an isolated gap.

In fact if two consecutive surviving gaps in one path are separated by removed interior vertices, every interior vertex is internal to both partitions. Thus the two flanks have identical membership there and travel together. Conversely the interior of any reported strip certifies a parallel itinerary from one old surviving pair to the next. A new adjacency spanning deleted ranks can be internal to neither source nor image in this convention. This proves the description, including when only one vertex survives on a cycle.

**Charge.** Write $D$ for the count of nontrivial open paths. It equals the number of source-only cuts, and the number of image-only cuts. Isolated points can never create nontrivial paths. Split at common cuts including the endpoints of the line. Call each resulting interval a cell. A cell containing no one-sided cut is exactly one whole source interval and one whole image interval. Bypass all these exact matches except the one at zero if present. This takes linear time. Identify matches by merging the two endpoint sequences. Each remaining source starts a chain of equal widths. Follow it to the remaining image, accumulating labels. Write in source order and place the inverse-order reference at the last image. Each edge is used at most once. Unvisited closed chains are unmarked and drop out. Compact both lists. The deleted cells have common endpoints, so $D$ is unchanged. There are now at most $2D+1$ cells and at most $3D+1$ strips. If $D=0$ the protected interval is fixed and we finish. Prune fixed strips again.

**Powers.** Keep the starts of maximal strings of the same strip in the $f$ direction. This selects unequal incoming and outgoing names, hence whole atoms. Zero stays, since equality there would require a fixed strip. If $h=|y-x|\ge w$, keep the strip unchanged. Otherwise retain the first $h$ source rows for $y>x$ or the last $h$ for $y<x$. Write $w=qh+s$. For positive displacement, the first $s$ of the retained rows have exponent $q+1$ and the rest $q$. For negative displacement the last $s$ have exponent $q+1$. Direct iteration at stride $h$ proves the formula. In image order the two nonempty pieces swap. Emit at most two power-labelled strips, already ordered locally on either side. There are no equal consecutive strip names now. This follows also because consecutive maximal strings have different original names.

**The ordered colour passes.** Colour the strips properly with four colours for the graph of possible consecutive strips, treating adjacency as undirected. For any $k$ names their two families of $k$ intervals have at most $2k-1$ nonempty overlaps. Each incidence exhausts at least one interval and the last one leaves at least one further interval exhausted or unmatched. Equivalently the bipartite incidence graph is a forest. There is no self-edge after powers. Thus even with both directions counted, each induced graph has a vertex of degree at most three. Linear peeling and reverse greedy insertion suffice. Permute the colours to give the outgoing strip at zero the smallest colour.

1. Select the rows where the incoming colour exceeds the outgoing colour. These are whole atoms. This first return yields maximal strictly increasing strings of outgoing colours. Each length is one to four. Keep that length on the strip.
2. Select the resulting strips of length at least two, by their sources. At most two singleton strings can occur consecutively, being strictly interior to a descending sequence of at most four colours. This second first return has length at most three.

The two passes together keep precisely strict local minima of the outgoing colour along the orbit. A direct test would look at three consecutive edges, so membership in a single old atom would need justification. The two-pass proof avoids that assumption. Each nontrivial orbit supplies a minimum. Zero is one. Each phrase consists of two to six post-power strips, rising to a peak and falling short of the next minimum. The two passes require no lookahead into an unconstructed return map.

**Simultaneous halving.** No two orbit neighbours from the start of the round can both survive, since if they do they remain neighbours after all the preceding restrictions. Two such neighbours cannot be strict minima. Thus no two consecutive vertices of **any** gap path can both retain both flanks. A path of length $\ell$ leaves at most $\lceil \ell/2\rceil$ vertices and therefore charges $D$ for at most $\lceil\log_2\ell\rceil$ rounds. Cyclic components only shorten, and disappear when appropriate. This proves the charge for all nonfinal rounds. A final scan is charged to the preceding output or the initial $r$.

**The price of a bounded return.** Start one record per maximal selected spatial stretch with a source ordinal, current position, width, spelling and a slot in source order. Maintain the live records sorted by current position. In one advance intersect with source strips by merge, translate the pieces and prepend the labels. The pieces of each strip form a contiguous sublist. Read these sublists in strip image order. Intersect with the sorted section, finishing the selected pieces and forwarding the others. Each proper split inserts one adjacent source slot. Finished records at each return length are in image order. Merge at most four such lists and enumerate the slot list to recover both orders without sorting. At each step the records have disjoint current intervals. Each source or section endpoint can split at most one, so the fixed number of steps takes linear work and space and creates linearly many rules. The second pass uses the same procedure.

Thus the initial bypass costs $O(r)$, all processing from after a bypass through the next bypass costs $O(D)$ per nonfinal round, and the theorem follows. Integer powers take one rule each. Expanding an exponent into binary multiplication would need separate accounting. A first-use evaluation can cache each completed word by an output offset, then copy on reuse. For a power fill by doubling and a final partial copy. This and a final repetition of a short orbit take linear time in the requested output.

## Reproduction

[program.hpp](program.hpp) is the standalone proof implementation for trusted bzip2 size ranges. It uses ordinary integers suitable for these ranges. [verify.cpp](verify.cpp) checks full dense first returns and gap arrows at each substep, the independent-set property, individual path and cycle shrinkage, the total charge, and the marked spelling against direct orbit iteration. Include proper short cycles even when the period does not divide the requested size. Compile with assertions enabled.

~~~sh
g++ -std=c++20 -O1 -g -fsanitize=address,undefined -no-pie -fno-omit-frame-pointer verify.cpp -o /tmp/spectrum-verify
/tmp/spectrum-verify
~~~

197,044 marked checks, including all binary and ternary last columns through 11 and 8, every permutation through 7 with unit and grouped strips, random exchanges and rotations. 772,066 induced-graph checks, 171,600,192 surviving gap checks, 664,404 open-path halving checks and 53,501 cyclic checks. The modular sources passed ASan and UBSan. The standalone export reproduced those totals at -O3.

**Pinned test.** [entropy.rs](entropy.rs) only uses the mibz2 scanner. [decode.cpp](decode.cpp) reads its trusted observation on little-endian hosts, obtains the runs and emits decoded bytes after RLE1. [census.cpp](census.cpp) computes the spectrum densely as an independent audit. Run from this directory with the pinned file named by the environment variable WIKI.

~~~sh
d=$(mktemp -d)
mkdir "$d/src"
cp entropy.rs "$d/src/main.rs"
cat >"$d/Cargo.toml" <<EOF
[package]
name = "observation"
version = "0.1.0"
edition = "2021"
[dependencies]
mibz2 = {path = "$(git rev-parse --show-toplevel)"}
EOF
cargo run --release --manifest-path "$d/Cargo.toml" -- "$WIKI" >"$d/e"
g++ -std=c++20 -O3 decode.cpp -o "$d/decode"
g++ -std=c++20 -O3 census.cpp -o "$d/census"
"$d/decode" <"$d/e" >"$d/plain" 2>"$d/per-block.csv"
bzip2 -dc "$WIKI" | cmp - "$d/plain"
"$d/census" <"$d/e" >"$d/large.csv"
python3 - "$d/large.csv" <<'PY'
import csv, sys
data = list(csv.DictReader(open(sys.argv[1])))
for key in data[0]:
    print(key, sum(int(row[key]) for row in data))
PY
~~~

Input SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. Exact on all 431 blocks. For one copy of the 233 large blocks the count is 209,697,662 inverse bytes, 24,971,004 entropy symbols including EOB, 15,141,602 runs and 15,141,815 strips after the mark. The charge beyond those strips is 12,612,234. Actual sum of $D$ across layers is 7,670,314. The decoder makes 31,098,643 interval advances inside the two bounded returns and creates 26,845,756 binary products and 53 powers in all, including exact bypasses. No saving from a fourfold repeated input is assumed.

**Limits.** This establishes a deterministic spectrum-sensitive compressed construction. It gives no free scanning, RLE, validation, CRC, assembly or ordered delivery. A colour peel, both sets of intersection scans, memory allocation, every grammar write and final expansion still have to be paid. Even the 26.85 million rules are of similar cardinality to the 26.57 million retained visits at Open threshold 16, with *additional* acquisition. The proof implementation is not a proposed i9 kernel. A useful open issue is whether the per-connection contraction can be obtained without writing most of the short-lived interval and colour records.
