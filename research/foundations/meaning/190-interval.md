# A rank reveal is a set of independent interval constraints · 21:44–21:47

The first provisional rule is excessive. If the native sources are already available, commit every corresponding group rank on first presentation. Further, when a reveal of p is needed, §188 refreshes an entire interval $[p,g)$ up to the next committed rank g. **Every** ready address in that interval may as well become authoritative then. A naive objection is that more early commitments can prevent a later refresh, leaving some other ranks unresolved and introducing a harder deadline later still. In fact the cost of this policy is antitone in the entire admission profile. We can solve this version exactly too.

Let the release numbers of a ranked fibre be $b_p$ in *increasing address order*, indicating which prefix of sources is needed. At each chronological request for p impose the following demand, for **every** $j\ge p$ in that fibre
$$
             \text{slot }j\text{ needs an update with a prefix at least }
             \beta(p,j)=\min_{p\le i\le j} b_i.
$$
Each rank j is now its own cell in §189. Initial writes to both halves of the line are mandatory as before. These charge *one* update to each of the covered slots for free. Subsequent rank updates cost one scalar field each.

**Lemma.** The interval refresh above is exactly the chronological greedy policy for all these individual demands, simultaneously. To see this, let $K$ be the committed indices, $t_j$ the prefix at j's most recent update, and take a maximum of the empty set to be −1. Maintain
$$
        \max(K\cap[0,j])=\max\{i\le j:b_i\le t_j\}.
$$
This holds after the first writes. For fixed p, the demand at j has failed iff no committed rank lies in $[p,j]$. Indeed having such a rank is exactly the condition $\beta(p,j)\le t_j$. Thus the failing j's are precisely the interval $[p,g)$. All have new $t_j=r$. For j in that interval, p itself is now ready and so every now-ready index in $[p,j]$ is made final. The maximum committed index is correct. For larger j, g was already committed, so their maximum cannot change due to updates at smaller indices. For smaller j there is no change either. The new minimum placeholders are at least as large as the old ones. Write in descending rank order as in §188.

**Extent of the result.** In a model where the only valid value for an uncommitted field is the lower envelope in §188, the individual constraints are necessary too if all true slacks $a_i-i$ are strictly increasing and exceed zero. For after p is known, j must store a slack supported by an anchor in $[p,j]$. Before the first readiness there this was impossible. This formalizes a version with one scalar per refreshed position, where future lower-envelope commitments cannot be guessed and an initial half-line store is the only free multi-rank update. When actual slacks coincide there may be savings. I pay the complete refresh including a write even if the old and new values coincide. The exact optimum is for the specified refresh rule, or for those individual interval obligations. A single half-line store might sometimes be possible later, or a supplied cut can change the nature of an obligation. No lower bound on unrestricted programs.

Combining this lemma with §189 gives a method to obtain the minimum start lead for the new rule. Even **without** evaluating a series of fixed points, the minimal prefix $r=s$ gives an online writer in the same information regime as it walks the native chain, with no grant of future visitation order beyond the source contents and the known binding. A lead chosen from offline traces for such a writer would remain a grant. Evaluate both.
