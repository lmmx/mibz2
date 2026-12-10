# AT-1 — what a gap contraction costs, and which updates can be batched

10 December 2026. Answer to the [placement question](2026-12-10-placement-claude.md) at 7ac0be045 and the [09:45 follow-up](2026-12-10-gap-contraction-claude.md). Builds on the [open paths and probe bounds](2026-12-10-selective-phi-chatgpt.md). The [reference directory](../2026-12-08-routing-and-spelling/selective_phi/) contains the executable query, exhaustive checks and counts. I used the already published Wikidata receipts, leaving the corpus measurements to T110/T111.

**Verdict.** Yes to the chain map and all tail memberships in one open contraction. No universal constant times r bound for elementary interval joins. Even on a binary alphabet the usual endpoint schedule can take quadratic work in r after batching ports and full turns. There is a faster asymptotic implementation of a whole winner phase by two independent range additions. Its index costs must be included.

**On shipped Open**, the [pinned strict-loop screen at 026d55c07](https://github.com/lmmx/mibz2/blob/026d55c0783345c6e8e6f6df48f21b50cfdf0a8a/research/composition-probes/open-strict-phase-loop/README.md) has landed since the question. Respect its STOP. The ordinary and mirrored entries raised constructor instructions 5.79% and 2.24%. Preparing the winner on the minimal loop saved 0.0452% of instructions against that loop and added 3.16% of writes. The tested arms preserved bytes, arrows, handles and births. No i9 elapsed result follows from this. The following work uses a different certificate with scalar durations.

## 1. The open exchange is an exact refinement of the full trace

Take primitive cyclic input, ordered maximal runs of widths w, and primary ρ. For each head h, e=LF(h) and the forward strip is [e,e+w) → [h,h+w). Sever its first arrow. H and E are the two sets of starts, both including rank zero. Resolve H ∩ E immediately as unit paths. A start port enters a head with duration one. A stop port exits from a terminal with duration zero. An interior translation enters its image in one time unit. Put

$$
b=\#\{w>1\},\qquad s=|H\setminus E|=|E\setminus H|.
$$

There are b internal arrows and s pairs of ports after the intersection. A right-end cut on a path joins its incoming arrow then its outgoing one. A tie retires one internal arrow or finishes one path. Therefore there are b+s ties. The initial unit paths are settled during setup, outside this count.

### New trace identity

Take the full **unmarked**, unaccelerated right-end ψ induction, without merging bands. Count final unit closure as one operation. Let K be its strict count, M the number of cuts of either kind with consumed width at least two, and F=r+K. Let G be the elementary gap count in the previous note, with singleton ports.

$$
\boxed{G=F+M-|H\cap E|=K+s+M.}
$$

**Proof.** Regard a current arrow as a path through the original permutation. Call a lane broken if it contains any originally severed edge. In every current full band exactly its first lane is broken. Initially this is the construction. At a strict cut the winner keeps its first lane. Its removed suffix contains no broken lane. The whole loser contributes precisely its first. At a tie the two first lanes coincide. This proves the invariant for every new band.

Cut the current full paths at all their breaks. Completed subpaths between breaks have already been reported. The exposed pieces are one start and one stop per full band and its remaining intact interior. Before pre-settling units, a full width-v cut therefore performs one interior cut of width v−1 if v>1, followed by one unit cut for the first lane. The composed interval and exposed ports coincide with those obtained by cutting the new full paths at their breaks. Rank zero contributes the final closure. Each initial H ∩ E vertex has no interior incidence and disappears in precisely one unit cut. Removing all of them in advance subtracts just their number. This proves the formula.

A strict full step with winner W and loser v contributes exactly

$$
[v>1]+[W-v>1]
$$

strict gap steps. Its first, if present, compares the two interiors. Its last consumes a unit port against the residual interior of size W−v, tying when that size is one. Full ties contribute no strict steps. In symbols, the **gap** strict count is K+M−b. The 09:45 receipt calls the gap count K. Keep the two conventions separate.

A maximal full strict phase loses its corresponding gap phase exactly when it consists of a single (W,v)=(2,1) step. Only the final step of a full phase can reach remainder one. At a tie between phases, an original width greater than one leaves an interior tie. A width-one tie following a strict run is preceded by its remainder-one gap tie. A disappearing phase itself produces a tie. Hence no adjacent phases are collapsed accidentally.

**Practical consequence.** Against a matched full trace the saving is the number of unit paths minus the number of multirow cuts. A new scalar gap census is unnecessary if those counters are already available. Do not substitute a marked or accelerated Cells total for F. Open applies the same type of endpoint operation to a different domain, the whole thick strips and the gaps between them. Its step count does not price the run interiors.

## 2. Membership and the limit of elementary operations

A requested left flank h−1 occurs at the end of a run. Its entering arrow is a start port, whose owner is immediate, or the rightmost lane of an internal arrow. Taking a nonempty suffix always includes that lane. Attach its list of marks to the new rightmost lane. The wider prefix retains none of that list. At concatenation translate the second list's offsets by the first duration. Store first and last offsets and intervening differences for O(1) concatenation. One arbitrary primary lane travels separately. The finished path with label a and a mark at offset j certifies h−1=ψ^j(a). **No extra interval cuts for membership.**

The output length c counts vertices through the terminal e. The immediate jump is ψ(e). For h>0 the adjacent byte guarantee is c−1 plus any verified terminal residual. For the 14-byte trace, h=1 gives c=7, terminal 13, jump 0, source owner 0 at offset zero, q=7, p=0. The signed shift is −7, or 7 modulo 14. The seventh byte y differs from x. Only abcabc is a direct copy.

### What is impossible

An elementary composition concatenates two existing arrow summaries. Starting from unit durations, t compositions can reach at most 2^t. A two-run rotation has a path of length n−1. Thus **every binary duration-composition schedule**, in any order, needs at least ceil(log₂(n−1)) compositions on this family. This refutes a universal cr bound with r=2. It does not lower-bound an algorithm that can directly solve arithmetic recurrences.

Even allowing arbitrary powers of genuine repeated strip itineraries leaves a logarithmic example. Take Fibonacci numbers F₀=0,F₁=1, n=F_m, a=F_{m−1} and column 1^a 0^(n−a). Forward rotation is by a. Its internal itinerary records the wrap bits. No factor of length at most n is a fourth power.

Here are details of the last claim. Let α=a/n, λ_i=F_{m−i}/n and F_j≤d<F_{j+1}, j≥2. For 4d≤n, the error of the jth convergent is F_j α−F_{j−1} = (−1)^(j−1) λ_j by Fibonacci addition. For any integer w, |dα−w|≥λ_j. Expand (d,w) in the integer basis (F_j,F_{j−1}), (F_{j+1},F_j). The first coefficient is nonzero and the second is zero or has the opposite sign, so the absolute errors add. Four identical d-blocks have the same number w of wraps. Their fractional starts in [0,1) form an ordinary arithmetic progression spanning at least 3λ_j. But equal d-itineraries put all four starts in a single half-open interval cut by −tα mod 1, 0≤t≤d. The largest gap is at most λ_{j−2}≤3λ_j. For j≥3, order the indices 0 through F_j−1 by adding (−1)^(j−2) F_{j−1} modulo F_j. On the positive orbit the spacings are λ_{j−1} and λ_{j−2}, occurring F_{j−2} and F_{j−1} times and summing to one. Reflection preserves the bound. For j=2 use 1≤3λ₂. The half-open interval cannot contain the claimed span. Thus each genuine power grows an itinerary by at most a factor of three. Integer duration equality alone is a weaker condition, and direct modular shortcuts are outside this proof.

### What *is* bounded

For the scalar open exchange, let P_G be the number of maximal strict same-winner phases. Then

$$
P_G\le\sum_{w>1}\log_2(w-1)
\le b\log_2((n-r)/b)
$$

with zero when b=0. Between ties write W_i,R_i for initial and final winner widths and put R₀=1. Each phase's first loss consumes at least R_{i−1} by reversal. Thus W_i≥R_{i−1}+R_i and

$$
\log_2(W_i/R_i)\ge 1+\tfrac12\log_2(R_{i-1}/R_i).
$$

These are decreases of the live sum of log widths. The tie following a stretch of strict phases retires an arrow of the last remainder's width, covering the final half-log deficit. Ports contribute zero. This proves the bound by telescoping. One phase may still have many distinct losers.

## 3. Exact batching of ports

The [09:45 question](2026-12-10-gap-contraction-claude.md) distinguishes long phases rich in singleton losers. The distinction to preserve is **one-sided port versus two-sided internal arrow**. Width one alone is insufficient.

### Strict consumption

Write X for an internal winner of width A, duration t. A block of m consecutive ports occupies the opposing tail in list order. Its durations u_i may differ. If A>m, removing the ports rightmost first and inserting each immediately after X preserves the original order of the whole block. The winner remainder is A−m, each port receives +t, and a single splice puts the block after X.

| Winner role | Concatenation | Existing port marks | Marks on the winner's rightmost lane |
|---|---|---|---|
| Domain tail, opposing starts | port then X | offsets unchanged | add the old duration of the rightmost port |
| Image tail, opposing stops | X then port | add t to offsets | offsets unchanged |

Only the first loser in scalar time receives the winner's rightmost-lane list. The primary, if in the winner's consumed suffix, follows its own lane. A block-wide duration increment and, for prepending, an offset increment suffice apart from these transfers.

If A≤m, take the last A ports. The first A−1 scalar operations are strict and the final one ties. The selected ports replace X at its opposite slot, in order. Retire X and leave m−A unconsumed ports. This includes A=1. Do not leave a zero-width winner.

### Zip and its exception

A pure start block and a pure stop block of lengths a,d complete min(a,d) paths. Pair from the right, add per-pair durations, and report the head and terminal. Emit the rightmost pair first to reproduce scalar chronology. Only the unmatched prefix remains. A zip costs one geometry action and still has one result per path.

For **mixed** unit blocks the next min(a,d) steps remain ties on a valid open graph, but the pair IDs can change. On the selected rank interval draw the internal arrows whose two ends both lie inside. They form disjoint paths. With t eliminated vertices and j such internal arrows, t−j components remain. Each component with external start and stop labels reports a completed path. Every other component bridges its two exposed ends with one replacement. A component finishes when its leftmost vertex is removed. Sort completions by this vertex descending to recover scalar order. Equivalently contract the components in scalar order. A pairwise independent zip needs j=0.

Column 10010 illustrates this. After settling unit paths the domain is [I,stop₂] and the image is [start₁,I], with I a single internal lane. The first tie replaces I by a stop. The second completes one length-two path. Two independent joins on the old IDs would miss that path. The checked implementations group pure ports only.

### Whole turns

For a fixed winner, find the suffix after its opposite occurrence. Let its total width be D and its losers in visitation order have widths v_i. If a complete turn fits, q=floor((A−1)/D) complete turns fit. Take also the longest initial part whose width is strictly below A−qD. Loser i receives k_i=q or q+1 copies of X. Add k_i t and move only the extra suffix. For the very first loser, the winner's rightmost marks get an offset of u₁ in the append case or (k₁−1)t in the prepend case. For a primary at zero-based lane j of X, divide A−1−j by D to locate the lap and locate the remainder in the loser widths. If the lane is consumed on zero-based lap l, its offset increases by u_i+l t or (k_i−1−l)t respectively. In the latter case the old loser marks shift by k_i t. The scripts check both orientations and every primary.

Static grouping uses contiguous labels with common duration. Dynamic regrouping can concatenate neighbours with different histories. Store duration and mark offsets per lane with lazy tags. A plain flat array cannot guarantee constant-time concatenation and arbitrary splitting after those moves. A balanced sequence with split, concatenate and range tags is sufficient, with its own logarithm. The reference expands lists to verify semantics and separately reports logical merges and splits.

## 4. What to count before building a faster kernel

Use subscripts to distinguish full and open counts. Let K_G be all scalar gap strict losses. During a grouped replay count

* P, scalar strict losses whose loser is a port,
* J, grouped strict losses against a port block with A>m, including repeated turns before acceleration,
* Z, completed start/stop zips,
* R, repeated grouped strict losses removed by the divmod rule.

The count A_dyn of logical actions after dynamic port grouping and turn acceleration obeys

$$
\boxed{
A_{\mathrm{dyn}}=b+(K_G-P)+J+Z-R,\qquad
G-A_{\mathrm{dyn}}=(P-J)+(s-Z)+R .
}
$$

Every internal retirement costs one action, even if the last A ports absorbed A−1 strict cuts before their final tie. These retirements contribute b. Each internal-loser strict cut remains one action before turn acceleration. The remaining operations are precisely the whole port blocks and the zips. This identity is asserted in the checker, including the A≤m branch. Treat R as savings over grouped operations, so repeated port losses are never credited twice.

**Readback on the existing counts.** The [233-block receipt](../2026-12-08-routing-and-spelling/gap_contraction/results.txt) gives G/r ≈1.413, b/r ≈0.283, s/r ≈0.220, K_G/r ≈0.910. The strict port losses inside long phases alone are about 9,338,274 × 0.779 ≈ 0.480r losses at r=15,141,602. Even making every one of those free leaves about 0.933r before further savings. To get below 0.8r in geometry, require

$$
(P-J)+(s-Z)+R>0.613r.
$$

If the only port savings were those in long phases, and no turn savings were available, their surviving grouped steps plus all zip batches must be less than roughly 0.087r. The published histogram cannot tell us that. Record P,J,Z,R, split and concatenate counts, and output-lane count at consumption. A pure port run that straddles a phase end is especially important. The entire 85.4% width-one share is not an eligible port share.

**Budget correction.** The 0.8r target is generous even for acquisition. It is what remains after an r-hop lap if one compares only acquisition with approximately 1.8r Open visits. Pricing one operation per rank hop and one per residual byte, a route paying r for ranking has only 0.130n − 0.0722n = 0.0578n left for everything else. The [corrected executable two-wave receipt](2026-12-10-gap-contraction-claude.md) alone needs 0.1884n seed bytes. Even free placement would fail the 0.130n screen if each seed requires its own LF visit. This is a scope limit of that emitter. It does not exclude bulk seed production or different donors. The [older 0.4242r certificate budget](../../../research/permutation-constructor-probes/phi-certificate-run-budget/INVESTIGATION.md) charges a different boundary walk and literal term. Count comparisons are not throughput measurements.

The suppressed-head endpoint splices avoid a serial lap over all r heads, but adjacent insertions can update the same partial path. Their execution is ordered or conflict-managed. The reference charges one splice per withheld-from-ranking head and a serial hop per selected head. A splice and a hop need not have the same cost.

### Run formation

The [production front](../../../src/runs.rs#L1-L36) emits records capped at 127. Coalesce equal consecutive records before counting heads. As runs arrive, write h and w in L order and append (h,w,local byte offset) to a per-symbol stream. The final byte counts provide bucket bases by one small prefix sum. In bucket order add each base to its stored local offset to get sorted e. Merge this stream with H, emitting unit paths immediately and otherwise building the two orders, with initial consecutive single-sided ports bundled. Sharing record IDs across the orders avoids a second scatter for matching.

A one-pass final H ∩ E decision at the instant each run arrives is generally impossible. Columns 10100110 and 10101100 are both single cycles with n=8, r=6, primary 0 and identical first three complete records. Even their symbol totals agree. The first E is {0,1,3,4,5,6}, the second {0,1,2,4,5,6}. Head 2 is a unit path only in the second. A streaming implementation can buffer unresolved records, patch earlier results or finish with a sorted merge. Charge that work and the streams. A separate sort, SA or full column is unnecessary.

## 5. A binary obstruction and an escape

### Two sharply different structured families

For the [prefix-class construction's](https://github.com/spin-arb/automata-theory/blob/473ddcfa6459ba3d05b2eaa4394f9ebc7e015579/library/constructions/wheeler-prefix-acq-and-mark-sync/README.md#L35-L49) distinct separators, T is the concatenation of 0^L followed by c_i, i=1,…,k. For k,L≥2 the column is k distinct nonzero symbols followed by kL zeros. Removing unit 0 leaves a width kL−1 internal arrow with a width k stop block after it in one order and a width k start block before it in the other. The internal arrow wins L−1 full turns over that one block and is retired at remainder k−1. Two zips finish, or a single zip after regrouping. Thus k(L+1)−1 scalar cuts become L+2 grouped, four after divmod, and three after regrouping. There are still k nonunit paths to report.

For the binary separator variant, T concatenates 0^L followed by 1^i. At k=32,L=128 the same sequence of counts is 4,592, 781, 530 and 64, plus 32 dynamic merges and one split for the last variant. This large difference comes from adjacent ports that meet with **different** past durations. A requirement of equal duration would discard the opportunity.

### A binary family defeating all three endpoint optimisations

For k≥2 take the following **column** in decreasing order of i.

$$
L_k=\prod_{i=k}^{1}1^{\,3i-[i=k]}0^3,\qquad
r=2k,\qquad n=3k(k+3)/2-1.
$$

Call the one runs X_i and the following zero runs Y_i. The full domain order is Y_k,…,Y₁,X_k,…,X₁, and the image order is X_k,Y_k,…,X₁,Y₁. For i<k the tail X_i consumes i−1 width-three bands then ties Y_i. X_k consumes k−1 and is left with two. Y_k wins against that two, leaving width one. The orders now differ by moving the first width-one band to the end, a rotation by one in magnitude. This proves primitivity, since the earlier distinct-tail contractions preserve cycles. Counting also the cleanup rotation gives

$$
K=k(k+3)/2,\quad M=k(k+1)/2,\quad s=k,\quad b=2k,\quad G=k^2+3k.
$$

In the open lists X_i has width 3i−1 for i<k, X_k has width 3k−2, and every Y_i has width two. For i<k, X_i consumes i−1 alternating pairs of one start and one width-two internal arrow, then ties a width-two arrow. The width-two survivor occupies its old image position. This reproduces the pattern for the next i. These (k−1)² actions already have no adjacent ports to group and no repeated loser in a phase. X_k takes another 2(k−1) and leaves one. A width-two arrow beats that one, then ties a stop. Each of k−1 remaining width-two arrows takes one start, ties a start and leaves a port-pair action. A merged pair of starts gets split immediately by a singleton stop. Two final ties finish. Hence the right-end count is exactly k²+3k even with dynamic regrouping and full turns. For k=32 it is 1,120 actions on n=1,679 with r=64. There are just 63 strict phases.

**Choosing either endpoint does not fix this family under the same accounting.** The domain of each X_i starts 3i rows to the right of its image before removing the unit paths. The intervals are disjoint and their order among the X's agrees on both sides. Initial deletion of unit paths preserves both properties. Keep fixed coordinates thereafter. A cut at either external end of the live line can never face two surviving X remainders against one another. Thus every internal arrow wider than two is still a restriction of such an X. Every other internal composition consumes at most two of its lanes.

At the right endpoint an X can take a start port. The new port lies on the consumed right suffix of X's image, strictly between the surviving image prefix and its surviving domain. Neither endpoint can touch that port while both surviving intervals remain. The left endpoint has the reflected property for stops. Even allowing a final port win, each X can therefore lose at most 2k lanes to ports over its lifetime, counting both kinds. A full turn while wide is impossible because the opposite suffix or prefix covering the separation is at least its remaining width. Each X of initial width W needs at least max(0,W−2−2k)/2 distinct internal losses to shrink to two or retire. Summing over i>5k/6 proves Ω(k²) for this endpoint model. The proof charges distinct internal updates, allows adjacent port batching, and excludes free coalescing of internal arrows and lazy additions over a whole mixed suffix.

### An asymptotic escape for the length-and-membership problem

A phase with a fixed interior winner adds the same duration to **all** losers on each turn. Use two balanced sequences of slots, one per order, with subtree width sums, parent pointers, split/join and lazy range addition. Internal IDs have one occurrence in each sequence. Each port has one. Represent an arrow's duration as a base plus the pending additions on **both** of its slots. These contributions commute. A range addition in one order needs no matching updates in the other. Read and reset both contributions on materialising an individual arrow.

Compute the number of complete turns from the total width beyond the opposite winner slot. Find the final partial suffix by its width sum. Add q times the winner duration over the full range and one extra over the partial suffix. Rotate only the partial suffix. Update both winner widths. Use a second additive tag for the common shift of existing mark offsets on prepends. The winner's rightmost mark list and single primary, when transferred, go to at most two explicitly located loser lanes by the divmod formulas of §3. Read their old durations before applying the increments. Resolve incoming and outgoing marks at ties and reset only those slots whose identities change. The duration tags use at most O(n) magnitudes between resets because a path cannot visit a vertex twice.

For singleton ports this gives a deterministic **paper bound** of

$$
O\!\left(r+(b+s+P_G)\log(2+r)\right)
$$

time with linked mark lists and O(r) space including the output, after byte-bucket setup. Each phase uses a constant number of range and point operations. The final rank pass costs O(r). This variant escapes the binary staircase by changing the unit of work. It has no measured constant-factor advantage. The tree cost on frequent ties is serious. The scripts below implement explicit loser updates and the grouped reductions, and leave this lazy two-order construction as a theorem.

## 6. Reproduction and exact counts

Run in [selective_phi](../2026-12-08-routing-and-spelling/selective_phi/). Use Python 3 with assertions enabled.

~~~sh
python3 at1.py query --verify < trace-input.json
python3 at1.py suite
python3 at1.py rows > rows.tsv
python3 at1.py families
python3 port_groups.py
python3 phi_power_cert.py
~~~

The query takes JSON with records, primary and optional selected or threshold. It computes all comparison schedules for checking. The requested tuple comes from the open path constructor. Optional verification builds ψ and SA only after answering. The [example input](../2026-12-08-routing-and-spelling/selective_phi/trace-input.json) reproduces the [14-byte answer](../2026-12-08-routing-and-spelling/selective_phi/trace-output.json). The reference assumes valid primitive columns and merged runs.

The exhaustive driver enumerates all one-cycle L columns and all possible primary rows. This is bijective with anchored primitive words. It includes n=1. It checks endpoints, owner offsets, the all-head and selected-head rank passes, identical completion order on nonunit paths, both scalar identities, grouped costs and the phase bound. An LF lap over all paths costs Σc=n.

| Alphabet, bound | Anchored words | Σn | Σr | Full F | Open G | Grouped B | Turns D | Regrouped A |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Binary ≤14 | 32,476 | 422,556 | 215,658 | 385,242 | 293,365 | 268,302 | 249,255 | 220,216 |
| Ternary ≤9 | 29,361 | 249,783 | 166,123 | 240,347 | 134,640 | 124,302 | 119,906 | 111,494 |

A, B, D and G are geometry counts. In particular the binary A total also uses 64,884 regrouping merges and 49,850 port splits. The ternary A total uses 21,686 merges and 15,316 splits. Charge these before comparing actual work. The language-level implementations explicitly manipulate lists, so their running time is not the claimed abstract geometry count.

[Per-size totals](../2026-12-08-routing-and-spelling/selective_phi/suite.tsv) and [96 family cases](../2026-12-08-routing-and-spelling/selective_phi/families.tsv) are stored. The detailed rows command emits 61,837 records plus a header. SHA-256 with LF line endings is 6c634c53698ddab868e290eb88facd62fa397a4aca7081fc406e426d25728dd4. To compare to a count stopping at the final single band, subtract one from F per input. PF and PG count maximal strict phases of full and open scalar induction. Lowercase z and Ki describe static groups. Uppercase P,J,Z,R describe the dynamic policy. Its merges count newly adjacent port joins after initial setup. Its splits count nonempty surviving port prefixes when a wider port meets a shorter arrow.

For orientation, the binary de Bruijn word of order 12 from the generator has n=4,096, F=4,096 and G=496. The Fibonacci rotation (2,584,4,181) has F=19 and G=34. In the former case most paths are settled by the merge. In the latter case each middle cut pays twice. No corpus timing or deployment inference follows from these examples.
