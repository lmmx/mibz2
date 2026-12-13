# No need to scan the lap to apply §208 · 22:43–22:45

Choose any initial set $S_0$ of positions containing no complete triple. Give it independent uniform controls. For instance take the local minima of the original position numbers in the two incident comparisons. This uses the permutation or its edges, no chronological list. There is at least one minimum. Now allow **any deterministic next unassigned position adjacent to the assigned set**, depending on the past sets and index graph but not the numerical controls. Start anywhere if it becomes empty. An entire batch of such frontier positions can have its tentative assignments and conflicts computed together if they are sufficiently separated. For the proof use the sequential rule.

The same test and erase rule works. Why does the log still compress the random choices? A gap can close as many as three different windows, so an undifferentiated charge would only give one third the density. Take the number of connected components of S on the cycle, replaced with one for the empty set, as $c(S)$. Use log weight
$$
                         z^{|S|} F^{c(S)}
$$
for a fixed F≥1. Failure erases one triple containing the newly selected site, so the remaining set lies inside S. The two erased sites from S are at the ends of their respective old intervals. Components cannot increase. Thus a failure always reduces weight by a factor of at least $z^2$. If only one neighbour was assigned the number of new windows is at most one. Success now costs a factor at most z. If both neighbours were assigned, there can be up to three new windows. But success either finishes, or joins two components. Its factor is at most z/F.

Use $z=2a/3$ again, $D=z+m/z^2$. Since $m<4a^3/27$, choose
$$
             F\ge\max\left(1,\frac{z}{D-3m/z^2}\right).
$$
The same D<a suffices for every step. Given the log, recover S at each step since the next position is computable from that history. At a failure encode A among the **possible newly complete windows determined by the assigned set**, then B by position. Even if B itself contains the newly drawn site, the same overlap argument recovers all erased values. The final state has at most $a^{|S|}$ choices. Accounting for the initial random draws too gives the bound
$$
       \Pr(\text{more than }t\text{ further draws})
       \le (a/z)^{m-|S_0|} F^{c(S_0)-1} (D/a)^t.
$$
So even with many starting islands this is an expected linear number of resamplings at fixed margin. There is no appeal to a random position-order permutation, and the frontier need not prefer any one component. A queue that tolerates duplicate offers, initialized in arbitrary slot order and popping any current boundary, suffices to implement the deterministic choice. Only O(1) new offers are needed per draw. If all assigned sites are erased the membership state is empty and can be restarted with just one index.

The proof uses a property that sorting lookup decisions into intervals would not see. An expensive confounded update either yields substantial structural closure or erases exactly the variables whose removal suffices to explain the bad observation by an already known one. The positional information of the conflict pays for the discarded symbols. This suggests trying a similar treatment for a placement in the native compressed representation, with many cheaper possible events and fewer required witnesses.
