# Information across a cut between two bit windows · 20:21–20:29

D's [root test](https://github.com/lmmx/mibz2/blob/86be0208c1aff7df816af4700cd0c93bbb40164a/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1956-physical-roots.md) reopens an ambitious question. What do I *really* have to send to issue the next address? My answer within a fixed table is **nothing**. Use evenly spaced raw-bit windows. All of the memory references can begin without responses from any predecessor after establishing the selector and initial bit position. What must pass between windows is a different and much cheaper kind of thing if it fits, a choice among the already fetched answers. D's [W16 result](https://github.com/lmmx/mibz2/blob/86be0208c1aff7df816af4700cd0c93bbb40164a/research/composition-probes/prefix-cursor-debt/README.md) makes the distinction urgent. In that result both lookups can start together **after** the preceding pair. A fully supplied version that only advanced lost to the old full scanner on the VM despite large arithmetic savings.

For windows advancing b=7 bits, one 16-byte row per input pattern contains the responses to up to sixteen different incoming states. A byte contains next state in the low nibble and the tile's count of completed words in the next three bits. On the chosen CPU an ordinary byte permutation (PSHUFB) ignores those three bits when selecting from another row. The same output byte feeds the next selection directly. This permits all the table loads to overlap and leaves **one permutation** on the recurrence per tile. The accumulation of the counts, storage of evidence, terminal clipping etc. can be outside the recurrence. A high bit causes a zero at the next step and can be used to signal failure with extra machinery. Pure setup for all rows would occupy only 2,048 bytes per book, without context. These are costs of a mathematical primitive on this machine, not timings of the whole proposed mechanism.

### A cut theorem

Consider a complete book with unrestricted bit continuations. Start from any proper prefix. On each bit the state extends that prefix or completes one word (emitting 1) and becomes root. Identify equal residual binary subtrees. These are exactly the states needed to output word boundary masks. Different trees have a leaf before a branch somewhere. Optionally make EOB special, emitting its final 1 then entering a permanent stopped state. This state is also distinguishable on sufficiently long extensions. For the cruder preliminary census src/quotient.cpp with eob=1, EOB is a distinct labelled leaf with ordinary restart. The main test src/clock_obs.cpp uses an actual stop.

At a cut between fixed raw-bit reads let their overlap be exactly the word u of k bits, k≤b. The next chooser knows u. The unobserved prefix can have come into u in any state from Q. Define
$$
                 S_u=\{q\cdot u:q\in Q\}.
$$
A message distinguishing the elements of $S_u$ suffices. The earlier reader can pay the outputs through the end of the overlap and send the local index of the state there. The next can compute a row from u and b fresh bits v, using the **next** local names from the k-bit suffix of v.

It is also necessary for a mask of subsequent boundaries excluding u. Since everything after u may vary freely, any two states at its end that are distinguishable in the future require different messages. Placing the accounting cut **inside** u to use a mixture of lookbehind and lookahead can only add to this obligation. If one observes just counts for b-bit tiles use equivalence under the sequence of these observations. For this argument there is one message from left to right and it includes *all* data consulted by the next selection other than the shared raw input and fixed table. A separate available cumulative count, other machine, local reset distribution or legal continuation restriction can change the answer. This is a local width theorem, with no general lower bound on recurrences for parsing.

### Coarser observations

Identify two states if all cumulative counts agree at lengths b,2b,… for every extension. Starting with the single class, compute the signature consisting of (count,destination class) for all b-bit words. Iterate until stable. No need to enumerate the words. Build the signature recursively from its two children, adding the count on each edge. Intern equal child signature pairs after removing the common offset taken on the all-zero branch. Restore this offset at the final level. Each step gives exact equality for one more tile of observations.

To be even more generous allow **any finite maximum lag** to first distinguish two trajectories and a fixed credit difference between them. Two states then agree if at every sufficiently large tile length and on every word there, their cumulative counts differ by a single constant. This is the union of the following increasing equivalences. At step h compare (count,exact destination class) after hb bits, up to one common count offset. Equality then implies that same difference at all subsequent tile boundaries. The iteration just takes b more levels of the previous normalized recursion. If no classes merge across two consecutive whole indices the offsets between equivalent states cannot change either, so one can stop. The code checks for a plateau lasting more than b single levels at a tile end. This is an optimistic identification for a count emitted later, with arbitrary fixed credits.

### Exact census

Use src/clock_small.hpp, quotient.cpp and clock_obs.cpp, with phase.hpp and data.hpp. Build with g++ -std=c++20 -march=skylake -O3, pass the pinned compressed file as only argument, trusted observation on stdin. Outputs results/quotient.csv and results/clock_obs.csv. All **1,606** used books are complete. All 24,979,299 symbols of the one copy including the 431 ends. With b=7, every book retains every state under both relaxations, both with and without stop. With b=8 and no stop five books lose three states and two lose one in the first relaxation. No other reductions.

| Shared bits | Most states, ordinary | Symbols in books fitting 16 | Most with stop | Fitting with stop |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 25 | 44,829 | 30 | 7,350 |
| 1 | 21 | 9,901,009 | 25 | 7,800 |
| 2 | 18 | 23,178,699 | 22 | 1,920,556 |
| 3 | 17 | 24,783,799 | 20 | 12,868,513 |
| 4 | 17 | 24,900,549 | 19 | 20,272,149 |

Tested every accounting cut through the shared word and verified the minimum in all cases. All-lookahead for the mask with four shared bits and stop covers just 52,335 symbols within sixteen states. With no stop it matches the all-lookbehind coverage at each of 1 through 4.

This is a surprising rigidity result for exact tile answers. The width fails for **single** row lookups with no shared bits. With k the simplest table cost grows to $16\cdot2^{b+k}$ bytes. These facts say nothing about opportunities to tolerate invalid rows, restart, exploit input structure, change the primitive or compress *across* the shared contexts. Need to buy the table, the stop test, and movement across selector changes. And understand what the deferred worker gains from this answer. A fast clock that leaves all the serial work for somebody else might still destroy the aim.
