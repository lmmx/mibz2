# Placing selected Φ copies from run records

10 December 2026. Follow-up to [long copies](2026-12-10-long-copies-claude.md) and [the placement specification](2026-12-10-placement-claude.md). The source experiments reviewed here are at [c5c9e6c6c](https://github.com/lmmx/mibz2/commit/c5c9e6c6c91653b97d4f6a4ab270850f262bb48d). The [small reference implementations](../2026-12-08-routing-and-spelling/selective_phi/) take no Wikidata inputs.

**Three results.** A partial exchange computes all chain lengths, endpoints and requested source memberships. The run tails need **zero extra interval splits**. The final serial ranking walk can be reduced to the selected heads by paying one endpoint splice per omitted head. In the raw run-record model even the relative shift of a single known long copy can require linear input probes. There is still room to reduce work *after* the scanner's pass.

There is a separate correctness issue with the proposed second pass. Some of its donors need the very gaps they are supposed to fill. Section 6 gives an exact test and a repair for T110.

## 1. Open can proceed independently

Keep [the strict loop at e3cead249](https://github.com/lmmx/mibz2/blob/e3cead249/docs/journal/2026-12-08-exchange/2026-12-10-endpoint-curried-chatgpt.md) and the three arms in the [09:22 handoff](2026-12-10-placement-claude.md). The [new suffix census at 58992a300](https://github.com/lmmx/mibz2/blob/58992a30071d5aa6b70c1efeaa6f23e150aa5a69/research/composition-probes/open-strict-suffix-price/README.md) supplies a better denominator. The explicit final packed stores go from 8,410,007 to 3,549,303, saving 4,860,704 (57.80%). That supersedes the six-setters-per-cut estimate for pricing. These are logical stores. The pinned assembly and PRL price still decide.

* Admit a Narrow ordinary strict suffix before the first pop. With winner w, width W, loser width v and its active predecessor p, require p different from w, W − v > 1, positive width(p) < W − v, and at least W − 1 free rule slots. Keep the scalar fallback on failure. Only 24 of the earlier 657,825 room tests failed.
* Leave the entry links alone, debit the remainder and publish loser handles and births in scalar order. The original active successor of w is the last distinct loser of a full turn. Stop upon consuming it. Looking at a predecessor **after scalar insertions** can miss a seam. The new census splits at the seam and counts 657,830 segments including nine single-loser identities.
* Commit the merged six destinations at a partial suffix exit, zero links at a complete turn. Publish width, cursor, steps and remaining = (entry remaining − W) + remainder. The strict phase cannot itself exhaust the retained cut. Preserve the next unconsumed candidate.
* Compare shipped Open with ordinary joins plus the splice, then empty/always-long handling, then lazy fixed payload. Empty winner leaves the loser as is. A nonempty winner of spelling length at least 15 always makes a long record with a nonempty loser. A fixes the left child, B the right. Keep growth, Wide, spiral and exceptional paths scalar. Require identical arena, handles, arrows and output, B5, Miri, pinned hot-block assembly including the caller, and PRL induction core-ms. No geometry change from the Φ experiment belongs in these arms.

## 2. The missing information in the two automata constructions

Use a primitive cyclic encoded word. Let H be the heads of the **linear** BWT runs including 0, E = LF(H), and ρ the primary rank. Write ψ for forward FL. SA[ρ] = 0 and SA[ψ(x)] = SA[x] + 1 modulo n. Use the primitive root first for periodic inputs. All coordinates here precede RLE1 decoding.

Stable bucket scatter gives the strip from [e,e+w) to [h,h+w) for each run (h,w) with e = LF(h). It costs a scan, counts and a scatter, O(r + alphabet size). Delete just the e → h edges. The result has one path from each head to a terminal. Row 0 is a one-vertex path and must stay in the cyclic accounting. With c vertices from h through terminal e inclusive, define

$$
J_+(h)=\psi(e),\qquad q=SA[h],\quad p=SA[h-1],\quad
\delta=(p-q)\bmod n\quad(h>0).
$$

J₊ is the immediate next original head. The shift is the forward ψ distance **from h to h−1**. The positive distance in the other direction is its modular negative. A linear copy uses actual positions or consistent wrap splits.

The equal-rank displacement lasts c positions. The guaranteed equal byte prefix lasts **at least c−1 bytes**. At each interior step ψ maps the two adjacent ranks to consecutive ranks and F agrees. At the terminal, F can differ. Thus the forward LCP is c−1+Y_e. The last byte of the c-position chart is L[J₊(h)]. It can be supplied as a literal, or promoted to a copy by proving the terminal equality. Match length, chart length and the jump to the next chart are different outputs.

* [#23, construction 1](https://github.com/spin-arb/automata-theory/blob/473ddcfa6459ba3d05b2eaa4394f9ebc7e015579/library/constructions/wheeler-prefix-acq-and-mark-sync/README.md#L27-L56) has the right rank paths. Its two-lap residual acquisition explicitly assumes physical run-boundary positions. The [checker](https://github.com/spin-arb/automata-theory/blob/473ddcfa6459ba3d05b2eaa4394f9ebc7e015579/research/automata-foundations/wheeler-prefix-acq-and-mark-sync/verify_wheeler_prefix_acq.py#L101-L165) uses the word and SA. One can instead compare F along paired ψ orbits from a same-letter terminal for at most L letters. Then emit low-LCP ranks by walking back along LF. This costs O(rL) navigation operations, with the predecessor structure charged separately. The result identifies equal-prefix classes. A clipped walk can stop before reaching the head.
* [#24, hypotheses and construction](https://github.com/spin-arb/automata-theory/blob/6f55fab3d6fb8f34d65bb66d09ba6bd6383e1673/library/constructions/phi-inv-tropical-prefix-class-monoid.md#L57-L102) goes further. The reset-min action gives a genuine earliest eligible physical occurrence for a class. The [implementation](https://github.com/spin-arb/automata-theory/blob/6f55fab3d6fb8f34d65bb66d09ba6bd6383e1673/library/realisations/phi_inv_tropical_prefix_class_checker.py#L158-L218) seeds its translation pieces with run-tail SA pairs, a wrap and, when necessary, the primary's rank successor position. Its [aggregation](https://github.com/spin-arb/automata-theory/blob/6f55fab3d6fb8f34d65bb66d09ba6bd6383e1673/library/realisations/phi_inv_tropical_prefix_class_checker.py#L284-L313) exploits supplied displacements. The minimum can be an interior member, whereas a Φ shift specifically wants the adjacent rank.

Neither interface supplies placement from scratch. Even #24's stronger source can become useful downstream if we can afford its input chart.

## 3. Gap-only elimination gives length, jump and owner

This answers (a), (b) and (c) in the 09:22 specification. [phi_paths.py](../2026-12-08-routing-and-spelling/selective_phi/phi_paths.py) is a direct implementation. It can run before the placement pass.

First settle every rank in H ∩ E as a one-vertex path, with next head ψ(e). These require a sorted intersection. Compress away these coordinates in both orders. Write

$$
b=\#\{i:w_i>1\},\qquad s=|H\setminus E|=|E\setminus H|.
$$

The number of nonempty translations is **b**, potentially much less than r−1. The remaining two lists contain

* b internal arrows [e+1,e+w) → [h+1,h+w), each of duration one,
* s singleton start arrows from an external label h into rank h for h in H minus E, of duration one,
* s singleton stop arrows from rank e to an external label e for e in E minus H, of duration zero.

A duration counts the real ranks **entered** by an arrow. The domain list has internal and stop arrows. The image list has internal and start arrows. Each list covers the same active ranks. There is no external return edge and no interior cycle.

### Elimination

Compose the image-tail arrow followed by the domain-tail arrow over their common right suffix. Add durations. For strict overlap the wider arrow is internal. Leave its prefix as remainder and reseat the narrower arrow on the winner's opposite side, exactly as in right-end induction. In a tie, compose the two arrows and retain their unconsumed ends. If both external labels are now present, report (head, duration c, terminal e, next head ψ(e)) and retire the path. The incoming and outgoing arrows at the same right endpoint cannot be one internal arrow, since that would close a cycle.

This is the first return on a collection of paths with loose ends. Deleting an active vertex concatenates its entering and leaving paths. Every wider arrow retains the unused prefix in the same order. Induction preserves the endpoints and the number and order of original vertices on every path.

**Exact work ledger.** Strict cuts keep b and s unchanged. An internal/internal or internal/port tie retires one internal arrow. A start/stop tie settles a path and retires a pair of ports. Hence exactly b+s ties and a separately charged number K of strict cuts. The number of elementary contractions is

$$
C_{\rm gap}= b+s+K .
$$

The implementation uses slow Python list operations to expose the proof. In a linked representation each elementary edit is constant work before mark readout. Compare with [Open's setup](https://github.com/lmmx/mibz2/blob/c5c9e6c6c/src/open/endpoint.rs#L685-L746). It uses the same operation on **whole thick strips** and gaps, plus output words. This graph keeps the interior of **every** run of width at least two. Open's 2.67M steps cannot be carried over.

### Source memberships come free of extra splits

A requested pair at h needs the rank h−1. This is the last position of an original run, hence either a singleton start or the last lane of an entering internal arrow. Give its incoming arrow a mark with offset zero. A right suffix always takes the last lane. The mark therefore follows the new composite's last lane. If both children have such marks, their concatenated list still belongs to that one lane. No mark stays on the wider remainder. An arbitrary primary inside a strip needs one lane index and one offset. Compare that lane with the suffix cut, then translate the index if it moves.

At concatenation, translate outgoing offsets by the incoming duration. Store the first and last offsets and successive differences along one linked mark list. Concatenation patches one difference, and the completed list can be read once. The primary can be kept separately. This costs O(1) work per join and O(number of requested marks) total readout. At path completion every requested rank x has (owner a, offset j), meaning x = ψ^j(a). There is no need to propagate a chain-head label per interior row.

For arbitrary supplied S, request ρ and the left flanks of S. If S depends on the computed lengths, either annotate all run tails and filter later, or use the selective contraction in §4. The cost of identifying S is part of the problem.

### Ranking only S

The exact output of each path is an arc h → J₊(h) of weight c. If ρ belongs to a at offset j, SA[a] = −j modulo n. For each needed source rank with owner f at offset u, SA[h−1] = SA[f]+u modulo n.

One can avoid a serial r-hop lap. Withhold outgoing arcs at selected heads S. Insert **the other arcs in any order**, including as they are produced. Each inserted h → j joins the open path ending at h to the path beginning at j. Neither field can already be occupied because the whole graph is one cycle and S is nonempty. Store both endpoints, total weight and requested offsets as above. Two endpoint-indexed arrays give constant-time concatenation. Finally each withheld arc leads to a known open path ending at another selected head. Rank these |S| weighted arcs from an arbitrary origin, then translate by the recovered primary.

The serial lap now has |S| hops and no short-head SA table. The bill includes r−|S| endpoint splices, their arrays, and identification of the requested marks. This trades serial dependence for memory work. The source shifts and absolute samples follow from the same calculation. A phase that starts inside a chart also needs a chart lookup. A match extending past its terminal needs a separate certificate and the correct resume row.

### Why counting pieces alone fails for elementary steps

For column 1 followed by n−1 zeroes, the open lists have b=s=1. They perform n−3 strict cuts for n≥3. A single accelerated turn can fix this family. With two runs of consecutive Fibonacci widths a<b in descending letter order, the lists instead have widths (b−1,1,a−1) and (a−1,1,b−1). The larger tail consumes the smaller tail then the unit port whenever b−a>1. The lists return to the same pattern with b replaced by b−a, reversing the winning role for consecutive Fibonacci numbers. Thus even maximal same-winner phases grow as Ω(log n) at fixed b+s. This refutes a universal constant times the number of pieces for these two move sets. An unrestricted arithmetic algorithm can exploit special rotations.

## 4. A second route that thins the exchange before contraction

[selective_phi.py](../2026-12-08-routing-and-spelling/selective_phi/selective_phi.py) is a separate constructor for S = {h : c(h) ≥ B}, B≥2. It recovers the actual shift without computing every membership. It is useful for separating the cost of **finding** short paths from the cost of **ranking** them.

1. From every terminal visit up to B−1 vertices backwards by LF, stopping on a head. Record only the complete short paths, including their vertices, lengths and immediate successors. If the cap is reached without a head, retain the entire path including the visited suffix. Let U be the union of the complete short paths, V its complement, A = |U| and s the number of retained paths. The unmatched heads are exactly S. If s=0, stop.
2. Compact the rank line by subtracting the number of deleted ranks strictly before each coordinate. On each original interior translation the two deletion masks coincide, because an interior arrow connects vertices on the same path. Consequently **each original run contributes at most one surviving interior strip**, of weight one, even if it had many holes. Write b for the surviving count.
3. At each remaining terminal e start with ψ(e) and traverse the already recorded short successors until the first surviving head h. Insert one singleton bridge e → h of weight w = 1 + sum of the intervening short lengths. Keep ψ(e) separately. Each omitted path is visited once across the bridges. A requested deleted coordinate is represented by its bridge terminal and the offset from there.
4. The result is exactly the weighted first return of ψ to V, with b+s pieces and total weighted mass n. Mark every bridge terminal, which is already a singleton. Lift the primary to its bridge when deleted or its incoming bridge when a retained head. Otherwise isolate it by at most two splits. Choose one retained head and locate its left flank. If the flank has survived and is internal to a path, it is the last lane of its incoming surviving strip. Isolate that incoming edge with at most one split and add one to its position. Thus **b+s+3 pieces suffice**, with at most s+2 marked positions.
5. Contract the weighted cycle. Each band carries duration and its first and last marks with offsets. A marked band has width one and cannot strictly win. On concatenation emit the internal successor across the seam, and close the last list at the end. Traverse the mark cycle once using the primary offset. If a bridge from e₀ reaches h after w ticks, and the next surviving terminal e after e₀ occurs after D ticks, then

$$
SA[h]=(SA[e_0]+w)\bmod n,\qquad c(h)=1+D-w,\qquad J_+(h)=\psi(e).
$$

Use a full lap when there is only one terminal. Ignore intervening auxiliary marks when measuring D.

**One source anchor suffices.** Label run tails by the head immediately to their right, modulo n. The left neighbour of a head follows its right neighbour for c−1 interior steps. None of these intermediate left ranks can be a tail because the corresponding right rank is not a head. One more step takes the left rank to the tail ψ((e−1) mod n), including the singleton at 0. Thus the return permutation on tails, in head labels, is

$$
J_-(h)=(\psi((e-1)\bmod n)+1)\bmod n .
$$

It is a second r-cycle with **the same weights c(h)**. This permutation comes directly from the previous strip in E order once each terminal is identified. Suppress the short arcs in it, accumulate their weights, and rank the surviving tails from the one anchor. That supplies every SA[h−1]. The reference takes another r−s short transitions. Alternatively isolate every requested incoming flank in step 4 and spend at most b+2s+2 pieces total, omitting the second short traversal. With one selected head the second traversal is unnecessary.

**Cost warning.** The cap scan alone uses r terminal inspections and exactly

$$
P_B=\sum_h\min(c(h)-1,B-2)=A-(r-s)+(B-2)s
$$

LF transitions. The first bridge construction adds r−s short links. Thus even the single-traversal version spends A+(B−2)s transitions before contraction. Charge sorting, membership and rank too. A comparison implementation can use O((r+A+P_B) log(2+r+A)) setup work and O(r+A) words, plus the elementary weighted cuts and mark readout with linked lists. Python uses linear list searches for transparency.

Taking the supplied **indicative** shares literally at B=16 gives about 0.10 + 14 × 0.083 × 0.0722 = 0.184 transitions per byte before contraction. At B=64 it gives about 0.388. These are counts of different operations, with the seam caveat below. The obvious starting point is **B=2**, independently of the desired copy length. There are zero LF navigation steps in classification. H ∩ E is a merge. Retain the superset, then filter. Compare the §3 open paths with this B=2 first return, including the bridge work. Neither comes with a speed guarantee against Open.

## 5. Trace from six records

Take the ordered records (1,1), (0,1), (1,1), (0,2), (1,3), (0,2), primary 0. Accumulation gives H = [0,1,2,3,5,8], E = [0,1,3,5,6,7]. For checking by hand the six strips spell ψ = [1,3,4,8,9,0,2,5,6,7]. The implementation stores the strips.

* The unit paths are 0,1,3,5. The other two are 8 → 6 and 2 → 4 → 9 → 7. With §3, b=3, s=2. Five ties and one strict cut recover the endpoints and owners. The primary is on path 0 at offset 0 and the source rank 1 is on path 1 at offset 0. Selecting only head 2 withholds its outgoing arc and costs five short splices. The final weighted lap has one hop.
* With §4 at B=4, terminal 6 reaches head 8 in one LF step, and terminal 7 goes back through 9 to 4 in two and stops at the cap. Charge six terminal tests and three LF steps. The retained ranks are [2,4,7,9]. The bridge is 7 → 5 → 0 → 1 → 3 → 8 → 6 → 2. It takes **five** short successor lookups and has weight 7. The primary lies at +2, the left flank at +3. The rank-packed cycle is 0 → 1 → 3 → 2 → 0 with weights 1,1,1,7. The reference takes three elementary contractions, then a redundant five-short-link dual check for the singleton.
* SA[7] = −2 mod 10 = 8. Hence SA[2] = 5, SA[1] = 1, δ = −4, c = 1 + 10 − 7 = 4 and J₊(2) = 5. The bridge successor of 7 is 2. Substituting 2 for 5 would skip the intervening heads.
* F[6]=F[7]=1 and F[ψ(6)] ≠ F[ψ(7)], so Y₇=1. Charge these comparisons separately. #23 puts ranks 1 and 2 in the same length-four class, with B₄ = [0,1,3,4,5,6,7,9]. #24 can give its minimum 1 once the physical inputs are supplied. The recovered word is 0001100111 and [5,9) copies 0011 from [1,5). Neither q nor p is the primary.

For [the companion trace](2026-12-10-placement-claude.md) on abcabcxabcabcy, the open calculation uses four interior pieces, two nonunit paths, six ties and four strict steps. The head 1 path has length 7 and terminal 13. Its six guaranteed bytes are abcabc. The terminal compares y with x, so the seventh byte must be supplied separately.

## 6. A correction to the two-pass operation count

In [twopass.cpp](../2026-12-08-routing-and-spelling/long_copy_candidates/twopass.cpp#L23-L40) the first sweep marks destinations without retaining the winning source or testing availability. The second sweep tests adjacency to those destinations. It permits both rank directions with no later-text test. This measures candidate incidence. Even requiring a later donor does not prevent a cycle.

Let A be abcdefghijklmnop and take T = AAq, L=16. The cyclic suffix order is 0,16,1,17,…,15,31,32. Pass 1 declares [16,32) a copy of [0,16). Each byte of the first A now finds a later adjacent donor in the second A. This gives **sixteen two-cycles**, with no overlap inside either copy. Nothing in either A can start. This is a small model witness independent of the production block-size filter.

**Exact seed set with fixed donors and two strict waves.** Let G be the pass-1 gaps, C the proposed pass-2 destinations in G with sources wholly in pass-1 destinations, and let (s,p,l) range over chosen first copies with s<p. Define

$$
I=\bigcup [s,s+\min(l,p-s)),\qquad
\mathrm{seeds}=(G\setminus C)\cup(G\cap I).
$$

Every gap outside C must be written. Every gap in I must already exist when the corresponding pass-1 operation starts. Conversely spell this union, execute pass 1 in text order (forward expansion for overlap), then copy the fragments of C still missing. All reads are now valid. This is minimal for the specified sources, wave order and allowed trimming of pass 2. Other scheduling or source choices can change the answer. Sort and merge the external read intervals, or use an integer sweep. Recount physical copies after trimming. An operation count does not identify the number of distinct run heads needed for both endpoints.

Also keep rank 0 as a real head and split the cyclic chart at the primary seam as needed. [phi_phrases.cpp](../2026-12-08-routing-and-spelling/long_copy_candidates/phi_phrases.cpp#L25-L35) substitutes a synthetic text zero for row 0. [phi_hybrid.cpp](../2026-12-08-routing-and-spelling/long_copy_candidates/phi_hybrid.cpp#L20-L45) uses s+k without a wrap guard. For column b followed by 16 copies of a, primary 0, the anchored word is 16 copies of a then b. The length-16 chart at position 1 agrees for 15 bytes. Its last b cannot be read from a. With primary 1 the source starts at 16 and an unguarded addition goes out of range. Check donor and destination seams, terminal letters, overlap policy, initialized reads and actual replay. The original-column CRC cannot certify a proposed copy plan. These are encoded-byte statements. A decoded emitter additionally needs the RLE1 entry and count-seam conditions.

## 7. Three raw-record lower bounds

**Model.** The input is an array with one record (letter, width) per linear BWT run, plus the primary, size, alphabet counts and designated query. No precomputed index accompanies the array. Each probe obtains one record. Even all widths, run starts and bucket sizes can be free. For a deterministic exact answer the following families force Ω(r) probes. The same holds in expectation on the base input for error at most 1/3 on every input. These are independent statements about individual queries. They do not lower-bound incremental work *after* a scanner has computed summaries.

### 7.1 A single known long copy can have a hard displacement

The construction extends the [one-query argument](2122-chatgpt.md). [phi_lower_check.py](../2026-12-08-routing-and-spelling/selective_phi/phi_lower_check.py) generates the arrays and checks the claims. Let m = 5^k, k≥1. Initially there are 5m rows. A row e is an edge from e mod m to floor(e/5). In an Euler tour its successor is dm+floor(e/5). Write d at row e. Every consecutive group of five is a permutation of the five letters, so stable LF is exactly the tour.

Split the graph into a Hamiltonian cycle on the m vertices and a residual Euler tour. The former is an Euler tour of the preceding de Bruijn order viewed in its line graph. The residual graph is balanced and weakly connected. Indeed every removed edge from v to w can be bypassed in the underlying undirected graph. Pick another surviving predecessor of w. It has the same five original out-neighbours as v and the two still share at least three. Relabel digits fixing 4 so the Hamiltonian cycle ends on A = 5m−5, entering m−1. Its entering slot cannot be 4, which would be a self-loop. End the residual tour at B = A+1. Arrange that its predecessor u has nonzero slot. If necessary cyclically rotate the successors of three incoming edges at B mod m in tour order to change that predecessor while retaining one cycle. Concatenate the two tours at m−1.

At each eligible group let a be its Hamiltonian edge in slot 1, 2 or 3. Let b,c be the other two interior edges in residual tour order. Exclude the last group and u's group. There are at least 3m/5−2 choices, since the Hamiltonian edge tails range over all m vertices and their residues give the slots. Cycle the three letters so a takes b's successor, b takes c's and c takes a's. Cutting a single cycle at a,b,c in this cyclic order and reconnecting as indicated gives another single cycle. The arc from B to A now additionally traverses (b,c]. Its length strictly increases. Each alternative changes three isolated run records, with disjoint supports across groups. Group boundaries are untouched.

Insert 5T copies of a new largest letter immediately before the last group, T = 13m. The new size is N=70m. LF within the inserted interval adds five, so each arc that formerly landed in the last group gains T vertices. Let A* and B* denote the shifted last-group rows. Set y=B*, primary u.

* The base LF distance D from y to y−1=A* is m+T. The alternatives increase it since the new intervening path has positive length after subdivision too.
* For 1≤j≤T, ψ^j(y)=y−5j lies inside the inserted run. The next step hits u, a head. Thus c(y)=T+1, J₊(y)=u, SA[y]=N−T−1 and SA[y−1]=SA[y]−D. The complementary arc contains the T+1 steps from u through the padding to y and additional edges, so this source is earlier, ordinary and separated.
* The flanks spell T equal largest letters, then agree for k more symbols. On old ranks the F letters in forward order read the original base-five digits from the leading end, since ψ sends x to group x mod m. The two ranks reached after T steps are A and B, whose first k digits agree and last differ. Thus the true cyclic LCP is T+k. In the first k shifts of this comparison no old row of the shifted last group is entered.
* The set of heads of length at least T+1 consists exactly of the four rows y through y+3. The other three of these also spend T steps in the inserted interior. The shifted A* reaches the new run head in T steps. At or before that new run head, any positive head has length at most k+1. Until it encounters a head, its right neighbour trajectory stays on the original rank range and reads the leading digits. Two distinct adjacent ranks differ within k+1 digits. A jump into the shifted final group itself hits a head.

Thus one source shift is hard even with the **entire fixed four-head selection**, queried destination, true LCP, chart length and next head supplied. This is a sparse selection with a growing length cutoff. It also excludes a uniform sublinear raw algorithm for arbitrary designated heads.

### 7.2 Length can remain hard with the two positions and jump fixed

Use the same five-letter tour with T=6m, size 35m after padding. Double each rank into two consecutive lanes carrying two copies of 3v for its letter v. At A* use private ascending symbols 3v+1,3v+2, and at B* use private descending symbols 3v+2,3v+1. These are last occurrences of their letters. Stable sorting preserves the projected LF and lane except for a swap at B*. The lift is a single cycle.

Take primary 2A* and y=2A*+1. SA[y−1]=0 and SA[y]=35m always. Forward motion stays on second lanes until the reversed split at B*, reaching 2B* after exactly the old LF distance D from B* to A*. All intervening second lanes are nonheads. The jump rank is fixed, the length D changes, and the LCP is D−1. Three disjoint equal-width records still distinguish each alternative.

### 7.3 Even the next head alone can remain hard

[phi_jump_check.py](../2026-12-08-routing-and-spelling/selective_phi/phi_jump_check.py) gives an independent arm. Use nine slots and m coprime to nine. Each of the slot triples {0,1,2}, {3,4,5}, {6,7,8} gives a balanced connected graph on m vertices, with row e directed from e mod m to floor(e/9). For each fixed slot, 9j+slot permutes the residues. Consecutive slots connect consecutive residues through the same endpoint. Concatenate the three tours ending on A=9m−7, C=9m−5, B=9m−3 in that order. For any j<m−1 rotate successors at 9j+1, 9j+4, 9j+7. The arc from B to A gains the segment containing C.

Insert 9T copies of the largest letter before the last group, T=6m, and double as above with ascending private splits at A* and C*, descending at B*. Primary 2A* and queried y=2A*+1 always have positions 0 and 63m. In reverse tour order from A* the first other split was B*, now it is C*. The jump changes from 2B* to 2C*+1. The padding guarantees a long path in both cases. All m−1 alternatives have disjoint three-record supports.

**Probe argument.** On the base input an exact algorithm must hit each support or its transcript is identical on an alternative with a different answer. For randomized algorithms couple the coins. The chance of hitting a given support must be at least 1−2/3, since otherwise the two answers agree too often. Sum over disjoint supports. In each construction r=Θ(m) and the alphabet is bounded. This proof works on valid run arrays without assuming that arbitrary weighted lists are realizable. It leaves the preprocessed case open.

## 8. Reproduction and the next automata-theory check

Run these with Python 3 and assertions enabled in [selective_phi](../2026-12-08-routing-and-spelling/selective_phi/). Each script prints its own receipt.

| Script | Receipt | Check |
|---|---|---|
| phi_paths.py | paths.json | 5,186 anchored cases with all memberships and selected absolute placements, two hand traces and ten Fibonacci pairs |
| selective_phi.py | results.json | 25,370 anchored column/threshold cases, 15,118 selected answers, 4,324 nonempty selections with deleted primary |
| phi_lower_check.py | lower-results.txt | 92 disjoint alternatives for each of displacement and length |
| phi_jump_check.py | jump-results.txt | 152 disjoint alternatives for the jump alone |
| seeds.py | seeds-results.txt | 11,704 anchored threshold cases and the AAq witness |

The two constructors take only ordered runs, primary and a selection or threshold. Expanded ranks occur in the independent small oracles. Explicit Python lists model constant-time splices and may be much slower. No timings, production approvals or new Wikidata measurements are implied.

**Reusable follow-up for spin-arb/automata-theory.** Starting from #23's disjoint terminal paths, implement an independent rank-only contraction with incoming last-lane marks and one arbitrary primary lane. Input ordered (symbol,width), primary, and explicit heads S or a chart-length cutoff. Emit for each selected h the tuple

$$
(h,c,e,J_+(h),a,j,q,p,\delta)
$$

where ψ^j(a)=h−1, a is the owning head, q=SA[h], p=SA[h−1], δ=(p−q) mod n. Distinguish the immediate jump from the next retained head. Return the primary membership separately. Before checking, forbid text, SA/ISA, the full ψ array, LCE and any physical coordinates as inputs. Test the b+s tie identity and zero-extra-split mark invariant, arbitrary-order splicing of unselected arcs, and independently the J₋ equal-weight return law. Compare the open calculation with B=2 weighted return. Count strip setup, unit paths, strict steps, ties, maximal winner phases, mark transfers, discarded-arc work, and serial selected hops separately. Seek a cheaper way to absorb the units **during** the run scan, or an obstruction in a model that explicitly credits that scan. Use small exhaustive and constructed inputs. T110/T111 retain the corpus work.

This isolates the remaining performance question. The raw input bound forces a scan. The endpoint method avoids opening every long path byte by byte. The engineering contest is how much additional dependent work survives after charging every discarded arc and every required seed byte.
