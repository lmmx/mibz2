# Other information that might be available at the same site · 21:23–21:25

The decoder of d in §181 receives the previous raw bit and the response byte. If it also sees the **whole current raw window** u, one can do better. Group all successful transitions by (outgoing shape, last raw bit, hit count n). The number of versions of d for a fixed such group need only be the *maximum over u* of how many different d occur within this group at u. The name used may depend on u. This is exact in the one-tile problem with all incoming states allowed. The same says how many names we need to get the whole hit mask. At n positive, knowing u and the first hit time is equivalent to knowing u and the whole mask, by reparsing only from the first hit. An assignment based on antichains of possible suffixes z following the first hit suffices regardless of their left padding and has exactly the suffix chain price in that model.

src/observations.cpp, src/obstats.py, results/observations.csv and .txt. Taking b=7 and the last raw bit as the context of a column choice. Mask (with no raw side information except the last bit), first hit time (same), chain (arbitrary padding), first hit time given whole u and d given whole u. As always exclude stopped transitions. True materialized prefixes with actual column memberships.

| Observation | Exceptions free table | Direct n | Two banks 1421 | Two banks 13211 |
| --- | ---: | ---: | ---: | ---: |
| mask | 81,557 | 3,033,641 | 2,643,534 | 2,452,389 |
| time | 61,222 | 2,016,332 | 224,679 | 209,164 |
| chain | 50,084 | 679,575 | 135,096 | 114,958 |
| time given u | 50,084 | 601,806 | 134,374 | 114,958 |
| d given u | 41,026 | 93,744 | 41,755 | 42,403 |

With both the incoming column and u, the obligatory price of the observation over the free clock falls to zero. Just apply the original transition table's mask for (incoming column, previous raw bit, u). If n is positive then the last set bit gives d. No-hit depth increments can still be used. This can cost a full additional delivery or reconstruction of the 4 KiB per book, plus lookup work. In fact it need only be a table of first completions, a nibble, or point directly to a dictionary of useful word products.

Try the first-hit compiler (§182), both ordinary and informed by d. In one group of 56 bits expose eight state bytes and the eight bytes of raw bits including one shared bit. A sender totals the eight counts by extracting bits 3..6 from every state byte and performing one grouped shuffle. Retain the final-byte poison. The critical property is exactly one PSHUFB per tile on the live trajectory, with **no other separate selections per tile**. Clip a final group to a literal marker, and supply the worker with the mask of the clipped tile as needed there. Determine which of the two information regimes really does better. A proof of change of the observation law needs to be confronted with that bill.
