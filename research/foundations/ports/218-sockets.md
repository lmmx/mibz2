# How many variable sites? · 23:15–23:19

The programmable transfer of §217 is **public** on the restricted hard family. Its wiring can be set given just c, without access to any of the independent messages. Give much greater freedom to an adversary trying to do better.

Take S local word gates of bounded fan-in with a fixed skeleton of wires. Even their functions may depend freely on c. In addition let them have $O(S+M)$ individual input and output ports of a word each, at prescribed locations. For each c, allow ANY set of at most q extra point-to-point word transmissions among these ports. A receiving port has a single sender. Sending ports may be repeated. The resulting computation must be acyclic for each setting, with the variable transmissions specified in advance given c. There is no restriction on the depth or number of alternations between fixed and variable communication. The initial packed input and final packed output ports may participate too. The size counts loaded data, with arbitrary local functions including data-independent tables allowed as in §212.

**Conditional theorem.** On the envelope of §217 at $b=\lfloor\sqrt h\rfloor$, along the unbounded sequence of §215, any such implementation under the network hypothesis has
$$
               S+q\log_2(2+q)=\Omega(M\sqrt h).
$$
In particular at linear packed size S the number of selectively addressed words must itself be $\Omega(M/\sqrt h)$ even with free knowledge of c and arbitrary local recoding. The fixed bound $S=\Omega(M\sqrt h)$ at q=0 and both bounds together for $S=O(M)$ match §217 up to constants. For the binary BWT, ignoring the syntax and using §213 gives the same lower bound in this model, with the corresponding bit length. This does not bound the number of message-dependent addresses sufficient in a more general model. It is an assertion about the power of transferring *unknown answers* on schedules that only require an independent key. A full answer dependent on the messages, even just its CRC, cannot be supplied free. This is why §215 mattered.

### Covering the possible transfers by one graph

For completeness a bounded-degree graph with $O(L+q\log(2+q))$ wires will route any chosen set of at most q such transmissions on O(L) terminals. It may be nonuniform and the switch settings are given freely in the coding proof. Here $L=O(S+M)$, and one can take q at most the number of receiving ports. Treat q=0 separately.

Pad the ports on either side to a common power of two $n_0$. Reduce n ports to n/2 as long as $n\ge 8q$, using an expander with the following weak property. Every set of at most q inputs has a matching to distinct outputs. To see existence let each input independently choose six outputs with replacement. A set of k inputs failing Hall on that set would have its choices within some k outputs. Thus the probability of any deficiency is at most
$$
 \sum_{k=1}^q \binom nk\binom{n/2}k(2k/n)^{6k}
 \le \sum_{k=1}^q [32 e^2 (k/n)^4]^k <1 .
$$
Here one applies Hall to all subsets. A high-degree output can use a binary tree with linear cost in its incident edges. Only one incoming path will actually use it. The geometric series of stages uses O(L) edges. Use the reverse construction to reach any required distinct receiving ports. The two resulting interiors have size O(q).

Permute those ports arbitrarily by a rearrangeable butterfly network (Beneš). To see the $O(q\log(2+q))$ cost, use one stage of pair switches at each end, two recursively permutable halves in between. Alternately colour cycles in the degree-two bipartite multigraph on pairs of inputs and outputs, one edge per wanted connection. Send one colour to each recursive half. Unused slots can complete a partial permutation arbitrarily. To handle repeated senders run a permutation of the distinct sources to the first slots of consecutive ranges as long as their transmission multiplicities. Fill each range from its first slot by a forward chain of copies, then permute again to the distinct destinations. Two permutations and a linear number of additional wires suffice. This uses q distinct output slots (or fewer) and one input slot per distinct sender. At no point does routing depend on the actual transported words.

Use this as a **fixed undirected network**, charging capacity w for every wire regardless of use. Prune unused edges in the code for a given c. The chosen routes can operate as independent subdivided edges and copy trees, even if the computation transmits at many different times. In the permutation stages one can implement the two connections of a used pair switch as two disjoint paths selected from a four-edge complete bipartite graph on its ports. That refinement prevents a spurious synchronisation cycle between paths with different availability times. The graph active for this setting is an acyclic code since it subdivides the given acyclic computation and groups only identical copies at a fork. High fanout in the fixed part can use ordinary copy trees. The total additional size and degree obey the same bounds.

### Applying the distance proof

Each message in §215 consists of $k=b-6$ bits, each requested terminal has A possible distinct sources, and there are $M/128$ source-terminal pairs. Equip the ports above with this input and output conversion. The capacity upper bound becomes
$$
 O((S+M+q\log(2+q))w + Mh\log(w+1) + Mk^2).
$$
The lower bound for routing a constant fraction, by §213, is $\Omega(Mak)$. At the chosen b the two trailing upper terms are smaller order. The claimed tradeoff follows. As before this is really a dichotomy. A family beating that inequality yields an unbounded coding advantage over routing on bounded-degree undirected graphs.

### Without a coding hypothesis, for specified geometry

In the tree metric of §216 let S_1 count fixed-cost word-edge uses and allow q additional direct word transmissions free of distance, chosen publicly from c. Give away the initial file on arbitrary fixed leaf shards, the membership promise of the restricted family, c and all local work. Each additional transmission enters at most a subtrees counted in that proof. Hence
$$
      w(S_1+a q)\ge D \sum_{t=1}^a(1-\rho/2^t)_+,\qquad D=M k/128 .
$$
In fact $\rho$ can be taken absolute even for $b=\lfloor\sqrt h\rfloor$. Before c all variable input bits together refer to at most a constant number of occurrences of each message bit (33 copies, two orientations, two affected nibbles, four bits). Summing local entropies over shards is no greater than this count over all message bits. Therefore $S_1=O(M)$ implies $q=\Omega(M/\sqrt h)$, without a conjecture and even with arbitrary coding inside the tree. It counts capacities, or informative complete transcripts with all site and timing facts charged. For message-dependent endpoints the upper charge $aw$ per direct word presumes *all* extra border information fits in that budget. In particular free signalling by a choice of destination is excluded.

This is tight in that geometry with a favourable but fixed placement and the stated promise. Each interval of $\Pi$ at depth $a+d$ with $d\ge0$ has a high lane prefix containing g, so all its pairs belong to one fixed group. Put its raw compressed nibbles at leaf g. In the same key immediately preceding it is an interval of the same pair type in segment two, with a fixed last orientation. Thus the local site can get even the starting orientation by §215. The lower MTF ranks of the types are known constants. Discard other placements for this purpose but put all those bits somewhere. For packed input give each leaf fragments of the words that straddle a boundary, padding with known zeroes and assigning every real input bit just once. There are O(M) original intervals, so even with this padding the total initial storage in words remains O(M). Every leaf obtains all its own settings by local computation, then sends the packed independent messages to the required recipient in a single public batch of $O(M/\sqrt h)$ words. This is tight for the bit placement and paid transfers just described. It does not prove that one can redistribute an arbitrary pre-existing input layout free of charge. If single copies of whole unchanged words are essential one would have to price those boundary transfers too.
