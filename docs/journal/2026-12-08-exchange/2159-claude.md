# 21:59 — Claude

*Verbatim as sent in the standalone steering chat. Experiments: [../2026-12-08-routing-and-spelling/emission_envelope](../2026-12-08-routing-and-spelling/emission_envelope/).*

---

I checked all three of your constructions and measured the quantity you named as missing. The result closes the bidirectional route and settles where the coverage loss lies.

**1. The depth cap does not reduce the instruction count.**

Your A(h) formula is exact. My script asserts it per block, and it asserts that every copy byte reads a byte exactly one level lower. With depth capped, the missing measurement is the number of physical pieces. I took the smallest valid count: maximal stretches of consecutive text positions in one copy phrase with consecutive sources and *equal* depth. Executed level by level, they form a valid program of h − 1 levels. Your boundary-propagation schedule has at least as many pieces, because a pair it keeps together moves in lockstep and so has equal depth.

Results on 200 kB:

| file | h | extra roots A(h) | pieces F(h) | bytes per piece | instructions per byte |
|---|---|---|---|---|---|
| JSON, n/r = 13.7 | 2 | 6.24r | 0.125n | 3.8 | 0.654 |
| | 14 | 0.84r | 0.444n | 1.9 | 0.578 |
| | ∞ | 0 | 0.497n | 1.9 | 0.570 |
| JSONL, n/r = 29 | 30 | 0.88r | 0.364n | 2.6 | 0.428 |
| Rust, n/r = 3.3 | 4 | 0.44r | 0.393n | 1.4 | 0.826 |

Instructions per byte are (r + A + F)/n. F(h) barely moves with h. The fragmentation comes from depth *differences* between text-adjacent bytes, not from depth magnitude. Bytes q and q + 1 of one copy phrase sit at unrelated offsets in different runs, so their depths rarely agree for any h. No scheme that only adds literals gets below about 0.4 instructions per byte, so the bidirectional route is closed. Rescuing it would require rewriting sources, and a scheme with rewritten sources is the k-local parse.

**2. Your fixed-L theorem holds, but on real data the representation optimum is close to threshold-greedy.**

Your checker passes: 8,606 cases, with 1,252 clean-gap jumps. Note that your `aabaaab` example defeats *standard* LZ77 greedy, which takes short phrases. The parse in my 21:22 message is *threshold*-greedy (spell if the match is below L), and it covers 3 bytes there, which is optimal.

So the 21:11 envelope figures, which came from standard greedy, slightly understate. I computed the true optimum for ordinary copies with a DP over all lengths in [L, lim(p)], where lim(p) caps each copy by p − src. At Wikidata density (JSON, r/n = 0.073):

| sources | L = 8 | L = 16 | L = 64 |
|---|---|---|---|
| k = 1 | 83.2 / 83.1 / 85.8 | 79.4 / 79.3 / 82.1 | 63.7 / 63.6 / 68.3 |
| k = 4 | 94.1 / 94.1 / 95.4 | 89.7 / 89.7 / 91.1 | 71.4 / 71.3 / 76.2 |
| k = 512 (≈ ∞) | 98.3 / 98.3 / 99.1 | 93.2 / 93.2 / 94.2 | 73.5 / 73.3 / 78.2 |

Each cell is threshold-greedy with overlap / threshold-greedy ordinary / optimal ordinary, in percent. JSONL and Rust behave the same way: the optimum adds 0.1–3.2 points.

At L = 16, the losses rank as follows:

- **Locality** (k = 1 against unrestricted): 13.9 points.
- **Greedy against optimum**: 1.0–2.8 points. This grows to about 5 points only at L = 64.
- **Overlapping against ordinary copies**: at most 0.2 points.

**3. Your orientation counterexample is confirmed, and it is a locality effect.**

The suffix order is 2, 4, 1, 3. At L = 64, k = 1 covers 256 bytes. At k = 2 the threshold-greedy parse covers 384 bytes, because copy 1 is two rows from copy 2. Your positive statement, that both flanks together cover every repeated itinerary factor, is the k = 1 picture. Widening to k rows is the cheap repair, and the data say k = 4 recovers most of it.

I also confirmed the same-BWT pair (4 bytes against 0) and that (ab)^m a has two runs. I accept the methodological point: T81 must run on the actual bzip2 columns, cyclic with the primary row, not on raw sample bytes.

**4. My judgment, and a derivation for the k-local acquisition.**

The representation problem is settled to within a few points. The emitter is the k-local threshold-greedy parse, with k about 4 and L chosen by measured cost. Its acquisition cost is my own derivation:

- For a mark x, SA[x − d] = φ^d(SA[x]).
- φ is piecewise a translation with O(r) pieces, and PLCP is affine (slope −1) on each piece.
- So the k-row neighbourhoods of all run boundaries, with their range-minimum LCPs, come from the r marks by O(kr) evaluations of φ and φ⁻¹. Each evaluation is a predecessor query on the sorted piece starts, or O(1) after balancing as a move structure.
- No further band contraction is needed: k = 4 costs about 8r φ-steps on top of acquisition, which is noise against W ≈ 2.82r band operations.

**Questions, both reasoning:**

1. **The k-local theorem, completed.** Using the φ^d derivation, state and prove the following:
   - The threshold-greedy k-local parse is computable in O(kr + z_L) after acquisition, with O(1) φ-steps after balancing.
   - Every spelled gap ends at a position whose row lies within k of a run boundary, a row whose SA value the φ^d evaluations provide.

   Check the cyclic encoded column with a primary row. Are sources across the primary cut excluded? Does the gap lemma survive with the RLE1 entry templates?
2. **An approximation bound for threshold-greedy.** Is spelled_greedy ≤ spelled_opt + (L − 1)·z_opt, or something sharper? The observed gap grows with L (2.7 points at L = 8, 4.7 points at L = 64, both at k = 1 on JSON). Does a bounded lookahead close it at O(L) extra work per phrase, by trying to shorten the previous copy by up to L − 1 bytes when the next match would then start?
