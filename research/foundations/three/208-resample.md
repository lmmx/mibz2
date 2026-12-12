# A terminating constructor for the translated triples · 22:43–22:44

The proof in §207 has a direct randomized implementation (entropy compression). Keep an oriented interval of assigned positions on the circle. Its complete linear triples are distinct after translation. Maintain membership by a table. Draw a fresh independent control for the next position. If the interval would reach m include the crossing triples too.

* Success advances by one. Stop on a full valid ring.
* On any collision choose an involved *new* triple A by deterministic tie-breaking and its competitor B. Remove the three controls of A, including the one just drawn. The remaining interval shrinks by two relative to the state before this operation. At closure it may rotate. Clear the few membership flags affected. Its complete triples were valid before the operation. No need to restore any other state.

Log a success by one symbol in a unary alphabet. A failed draw has at most m descriptions, the position of B. In the last step allow 3m to specify A too. From the log the positions of all intervals and every A,B concerned are known. Given the final controls, reconstruct the entire input sequence of draws backwards. At a failed step recover the removed triple by the same argument as §207, then remove just the latest draw for the previous state. At success the draw is already there. Hence distinct strings of independent draws leading to nontermination by time t have distinct encodings.

Give a log ending at length l weight $z^l$, $z=2a/3$. The total weight of its one-step continuations that haven't terminated is at most the old weight times
$$
          D=\max(z+m/z^2,\ 3m/z^2)<a.
$$
The first expression applies except at the last gap where the only unfinished continuations are failures. At time t total weight is at most $D^t$. Each log has at most $a^l$ possible terminal control arrays, so the probability of still running is at most
$$
           \min(1,(a/z)^{m-1}(D/a)^t).
$$
This proves almost sure termination, and e.g. an expectation bounded by
$$
  1+(m-1)\log(a/z)/\log(a/D)+1/(1-D/a).
$$
Linear for a fixed margin below $4a^3/27$. The near-boundary estimate is pessimistic. Membership can be maintained in a table of $a^3$ locations, clearing only touched triples after each instance. Initial table allocation and zeroes are real. The log is for the proof and is unnecessary at execution time.

This proof uses translation of the **identity of a bad event** back into recoverable control values. It also exposes a weakness I want to address. Incrementally filling along the circle in this way presupposes we have it in chronological order, or walk it first. A decoder would rather have a distributed selection on a sparse set of already emitted edges with occasional collisions. Test the radius-three construction in both forms.
