# Packed inversion by measuring both ends of an excursion

Independent foundations inquiry, 12 December 2026.

**Result.** A last column of $n$ letters packed in $b$ bits per letter, with a marked rank, admits deterministic inverse BWT in

$$
O\!\left(n\min\{1,b/\sqrt{\log n}\}\right)
$$

word operations, including preprocessing and packed output. Use a word RAM with $w=\Theta(\log n)$ bits per word, $w\ge\lceil\log_2(n+1)\rceil$, bit operations, shifts and ordinary word arithmetic. Assume the ordered alphabet is given by unsigned $b$-bit integers. For the linear fallback assume $b=O(\log n)$. The working space in words has the same upper bound as time. Tables are constructed within this bound. For a fixed alphabet this is $o(n)$ work even when all runs are short. No sentinel, primitivity, probability or supplied sample positions are required.

The result addresses the question raised in the [packed inversion sweep](../../../docs/journal/2026-11-24-algorithm-level/external/packed-inversion-sweep.md). The [power construction](../../../docs/journal/2026-12-08-exchange/2026-12-10-2202-seat-b-power-probes.md) propagates a route record at every rank. Here the only observations transported through the column are single bits. The essential trick is to **measure the length from both ends**, so that only a sparse set of rows ever needs an address. I make no priority claim relative to the literature. The relationship to bzip2-sized blocks is discussed at the end.

## Semantics

Let $f$ be the standardization of $L$, i.e. the map sending row $x$ to the zero-based stable rank of $L[x]$. Put $g=f^{-1}$ and $F=L\circ g$. Use the forward reading convention. From the primary $p$ emit $n$ letters of

$$
S_p=F[p]\,F[g(p)]\,F[g^2(p)]\cdots .
$$

For a valid BWT this gives its inverse at the stated mark. For arbitrary last columns it specifies how to extend a short cycle, even if its length does not divide $n$. With the opposite convention one may instead write the successive $L[f^i(p)]$ backwards from the right output edge.

The infinite words $S_x$ are in nondecreasing order of $x$. Indeed $S_{f(x)}=L[x]S_x$ and $f$ preserves order within each letter. Induction proves the claim for every finite prefix. For any word $u$ the interval of ranks beginning with $cu$ is obtained from the two ends of the interval for $u$ by counts of $c$ in prefixes of $L$, adding the number of letters strictly below $c$. This holds with ties and separate cycles.

## 1. Routing a bit

Take $k=\lfloor\sqrt{\log_2 n}/b\rfloor$ and use the linear stable radix sort and ordinary walk if $k<2$. Constants and finitely small sizes are harmless. Below $bk\le\sqrt{\log_2 n}$, so $2^{O(bk)}$ and $2^{O(k\log(k+1))}$ are $n^{o(1)}$.

Factor the stable sort by $L$ into $b$ stable binary partitions, least significant bit first. Save the one-bit selector at each stage and its number of zeroes. Apply a partition to a packed Boolean vector by extracting zero and one subsequences and appending into two streams, and undo it by taking from the same streams in selector order. A table with two short inputs of $\lfloor(\log_2 n)/8\rfloor$ bits each gives either operation in constant work per chunk, including stream lengths. Use two word loads at unaligned boundaries and handle the final partial chunks explicitly. Precomputation by enumeration costs $n^{1/4}\operatorname{polylog} n$. Counts and listing nonzero positions with constant overhead per chunk and per reported bit use the same technique.

Hence a whole bit vector can be sent along either $f$ or $g$ in $O(nb/w)$ time. Build the factorization itself by extracting and partitioning the remaining letter planes, $O(nb^2/w)$ work. Obtain the initial planes by short tables on chunks of whole letters, at most one table call per plane per chunk. Count queries in prefixes needed above can use the saved binary partitions with word-level prefix sums. Follow the prefix interval through the chosen binary branches to obtain a frequency in $O(b)$ work. This is the usual wavelet matrix calculation. All frequency queries below together cost $n^{o(1)}$.

## 2. Any sparse marks will do

Suppose a Boolean vector $J$ contains $p$ and $m=O(n/k)$ marks, each with a strictly positive first return to $J$ in at most $D=O(k)$ steps of $f$. Unmarked cycles can be ignored. For a marked $x$ write

$$
d_x=\min\{i>0:f^i(x)\in J\},\quad
y_x=f^{d_x}(x),\quad
W_x=L[f^{d_x-1}(x)]\cdots L[x].
$$

$W_x$ spells the forward journey from $y_x$ to $x$.

1. Send the set of marks along $f$. After each step $d$ extract the intersection with $J$ in ascending rank order as $Y_d$. Remove those hits from the moving set. In the other direction the same procedure using $g$ produces $X_d$. Exactly $X_d=\{x\in J:d_x=d\}$ and $Y_d=\{y_x:x\in X_d\}$. No identities travel with these sets.
2. For $i=0,\ldots,D-1$ take the $b$ bitplanes of $L\circ f^i$ by sending the previous planes along $g$. At every stage extract only the positions in $J$ in rank order into packed bit streams. This is another binary partition. The resulting $Db$ by $m$ bit matrix gives every required letter. Transpose it in $O(m+Db)$ work. Indeed take squares of side $a=\lfloor\sqrt{(\log_2 n)/4}\rfloor$ with padding. Each takes $O(a)$ work to gather and scatter using a single table over $a^2$ bits. Only a constant number of squares span the short dimension. Reversal by letters, removing unused letters and alignment of short keys may also use tables.
3. Within distance $d$, **stable sort $X_d$ by $W_x$**, then zip with the already sorted $Y_d$. This gives exactly $(x,y_x)$. To prove it, stable sorting the entire rank set by the reversed $d$-letter histories gives $f^d$ by induction on $d$. Its restriction to $X_d$ has precisely the known image set, and order among ties is unchanged. Equal distances are essential. First-return words of different lengths can be proper prefixes of one another.

All sparse lists can be joined by rank and sorted in $O(m+\sqrt n + n^{o(1)})$ work with a constant number of stable radix passes. For example, sort the distance assignments once by row to join the transposed histories, then by the pair (distance, word) stably. Store at $y_x$ the record $(W_x,x)$ with sparse addresses converted to ordinals in $J$. Read forward from $p$ until $n$ letters have been emitted. On first reencountering $p$, repeat the packed prefix by doubling and truncate, so a short cycle requires no extra visits.

Total work given $J$ is $O(nkb^2/w+n/k+\sqrt n)$, as required. In particular the argument avoids an expensive transpose on **all** $n$ histories, and avoids a rank directory on their potentially large alphabet.

## 3. Deterministic sparse marks

Use future prefixes of length $3k$ as types. Declare a type periodic if it has a period between $1$ and $k$ inclusive. Otherwise call it ordinary. Enumerate all intervals for prefixes through length $4k$ by the counting rule above. Time for enumeration and polynomial work on this collection, even quadratic in the number of types, is $n^{o(1)}$. No substring of the unknown text is supplied.

A periodic type determines a unique two-sided infinite periodic extension of least period $q\le k$ in a definite phase. Two such extensions matching on $2k$ consecutive letters coincide. In fact for periods $q,r$ it suffices to match on $q+r$ letters. Comparing offset $q$ at $r$ consecutive places then shows that $q$ is a period of the second extension too. It follows that two periodic rows within $k$ forward steps have aligned extensions and all intervening rows are periodic. Different consecutive runs of periodic rows are separated by at least $k$ ordinary rows. There are $O(n/k)$ finite runs of either kind. Mark the first and last rows of each finite run, found by comparing the type mask with its one-step shifts.

### Ordinary rows

In any forward window of $k$ ordinary rows the $k$ types are distinct. A repeat at distance $d<k$ would give the first type period $d$. Give all ordinary types a common total order. In every such window mark its left or right endpoint if that endpoint has the smallest type. Every stretch of $2k$ ordinary rows receives a mark. A smallest type in the stretch wins a window of length $k$ starting or ending at it.

There is an inexpensive order giving at most $2n/k$ endpoint events counted with multiplicity. All window types and their weights (numbers of occurrences) are known from the $4k-1$ letter intervals. Among the remaining types choose one with positive weight of windows containing it and with endpoint weight at most $2/k$ times that weight. Summing over types counts each undisposed window twice and $k$ times respectively, so such a type exists. Give the chosen type the next smallest priority and discharge all its windows. Repeat until done. The weights only enter in word-sized counts or constant-word comparisons.

Marking the left endpoints now just sets a union of rank intervals. Collect the right endpoints by moving the corresponding left-end mask $k-1$ steps along $g$. Entirely ordinary cycles also obey the window property. A cycle shorter than $k$ would itself be periodic.

### Periodic rows

For each periodic phase $u$ define its *depth* $t$ to be the number of letters beyond $3k$ that agree with its continuation before first disagreement, or infinity if there is none. At finite depth distinguish the two signs, the actual letter at disagreement being smaller or larger. Within each phase interval the smaller sign occurs from the left in increasing depth, the larger sign from the right in increasing depth, leaving any infinite rows in the middle. This is lexicographic order. Depth-zero counts for both signs come from the intervals of length $3k+1$.

Call a row successful when its $L$ is the letter expected immediately before that phase. A successful row moves by $f$ to the preceding phase at depth one greater and with unchanged sign, or from infinity to infinity. A failure leaves the periodic rows, by uniqueness on the overlap. Conversely every positive finite depth arises from such a successful row. There are at most $O(n/k)$ failures, one per finite run. Build this success mask in $O(nb/w + n^{o(1)})$ work by comparing the packed planes to the known expected letter on each interval. List failures in spatial order with constant work per reported position and per chunk.

Mark all finite depths divisible by $k$. In time along $f$ each finite periodic run has depths $0,1,\ldots$ up to its end. Hence this adds at most $n/k$ plus the number of finite runs. If an infinite phase occurs then its rows cycle through the $q$ phases. The bijection between successive infinite groups is order preserving. Therefore $f^q$ is the identity on these rows. We need no marks on them except $p$ if present.

Together with the run endpoints and $p$, these rules give $m=O(n/k)$ and $D=2k$ suffices. It remains to acquire the finite-depth marks without one iteration per row.

### Paying for the periodic marks

Process a family of $q$ phases and one sign, with a cursor in each phase starting at its outer end. Let $a_i$ be the number at the current depth in phase $i$, initially the corresponding depth-zero count. Consume $a_i$ successive positions at cursor $i$ and set the count at the preceding phase at the next depth to the number of successes consumed. Mark all consumed positions when the depth is a multiple of $k$. Stop at aggregate count $A=\sum a_i=0$. The previous paragraph proves the recurrence exactly. There is no need to have found the dividing point of the two signs in advance.

While $A>k^2$, one ordinary iteration over all $q\le k$ phases costs at most $O(A/k)$ plus failures and reported marks. Cursors into the lists of failures give these counts directly. The aggregate never increases.

After $A\le k^2$, take epochs of $k^2$ depths, possibly starting at a depth that is not a multiple of $k$. Here are implementation details of the word-RAM bound, since merely stating this recurrence would still permit linear work.

* Save each spatial cursor at epoch start. No cursor will advance by more than $k^4$ within this epoch. In a packed state keep all $a_i$, cursor advances since the epoch start, the relative location of the next failure at each cursor (or a sentinel beyond the epoch's reach), depth modulo $k$, phase count and remaining epoch length. The state costs $O(k\log(k+1))=o(\log n)$ bits.
* A universal table advances this state to the next event. If a failure lies in the next ranges to be consumed, return the index of **one** such phase. The caller obtains the next failure from that phase's external list and replaces its location. To count multiple hits correctly, keep a packed vector of pending failure counts, initially zero, incrementing the indicated count on each such return. No cursor advances until all failures at that depth have been counted. The new counts then use $a_i$ minus pending failures, and the old $a_i$ give the cursor increments. Future unknown failures can never occur before the known one on their tape.
* On a marking depth the table reports positions one at a time as (phase, relative offset). A small enumeration cursor prevents repetition. It also returns on exhaustion or epoch end. All local counters, flags and offsets still fit the stated size. An explicit construction runs this finite calculation on all states, checking validity or limiting each entry to one epoch of internal updates. Its cost is $2^{O(k\log(k+1))}\operatorname{poly}(k)=n^{o(1)}$. The absolute addresses live outside the table. The two signs may use independent cursors on the same failure list from opposite ends.
* Initialization and settlement take $O(q)$ per epoch. Every completed nonempty epoch consumes at least $k^2$ rows, so this costs at most $O(1/k)$ per consumed row. Charge one last partial epoch per family and sign to the $n^{o(1)}$ family count. The other calls cost constant work per failure or per mark.

Thus deterministic selection fits $O(nkb/w+n/k+n^{o(1)})$. Combining with §2 proves the result. In particular the cost of finding the marks has not been assumed away.

## 4. What this buys, and what it costs

For fixed $b$ the construction can invert a worst-case high-run column using $O(n/\sqrt{\log n})$ probes, word operations and word space. In particular a linear addressed-work obstruction for every packed algorithm cannot follow from having a linear number of singleton runs. The argument uses growing word length, repeated packed passes and global tables. It says nothing of the kind for a fixed number of streaming passes, or for one row per machine word.

At $n=900{,}000$ and $b=7$ the stated choice of $k$ would already take the linear fallback. For scale, forcing $D=8$ on seven-bit column data, the direct measurement above uses 49 whole-vector shuffles for letter histories alone. At seven binary partitions per shuffle, this is 343 full bitplane partitions before accounting for mark discovery, distance measurement, extraction, sorting and output. Even a perfect constant hidden in the asymptotic bound would tell us little about the i9 pin. I would look for a different way to share the bit observations across time. The proof is about **how a complete pairing can be acquired without transporting a full address at every row**.

## 5. Checks

From this directory, on a 64-bit system with a C++20 compiler, run

~~~sh
g++ -std=c++20 -O1 -g -no-pie -fno-omit-frame-pointer \
    -fsanitize=address,undefined -Wall -Wextra verify.cpp -o /tmp/verify-packed
/tmp/verify-packed
~~~

Observed with GCC on Linux

~~~text
arbitrary 141764 rows 985049 marks 497325 spellings 497325
selected 22835 maxspan 30 windows 431158 endpoint 228367 periodic 844440 finite 769229 marks 115368 failures 13742 heavy_layers 2159 epochs 20745 events 114399
total 164599 rows 2335238 marks 866168 spellings 520160
~~~

The first test covers every binary last column through length eight and ternary through length six, every nonempty subset as marks and every selected primary. The second covers all binary columns through length eleven and ternary through length seven at three values of $k$, then seeded larger tests, including interrupted repeats and many distinct run lengths. It checks the span, every paired address and spelling, the predicted periodic type and, on short inputs, the exact depths at which marks are due. Tests also passed with BMI2 extract and deposit enabled.

[measure.hpp](measure.hpp) implements the two-direction reading and sparse transpose. [marks.hpp](marks.hpp) implements the selector. [verify.cpp](verify.cpp) uses independent dense oracles. These are semantic tests with byte input and output, 64-bit keys and $4bk\le64$ for the selector. The tests evaluate the finite transition at each event on demand instead of constructing the universal table. They build the initial planes by a scalar loop. The proof gives the asymptotic cost. The tests check the transitions and the resulting words.
