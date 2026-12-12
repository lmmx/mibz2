# A mask gives every start before a single request is made

12 December · [Motivation](PLAN.md) · [Reader](slab.rs) · [Prior failure](../representatives/README.md)

The earlier packet reader used the length of each instruction to learn the address of the next one. One bit per original identifier, marking a nonliteral, suffices to identify **all starts simultaneously**. The same choice of the shortest instruction list is available without following that dependency. On the pin paying for this computation more than halves the median price of making the checking registers. It brings the combined consumer level with ordinary ID spelling in the same trial. The case for this computation is that the decisions can be held instead of the bytes.

## Split the work into independent groups of at most 64 visits

In one group every dictionary call is compulsory. Each instruction starts with one such call if present, then uses up to eight literal bytes. Therefore in a run of L literals following a call we need at least max(0,ceil(L/8)−1) extra starts. At the beginning we need ceil(L/8). Greedily filling every packet attains these bounds simultaneously. A group boundary may cost an extra instruction.

Let C be the bit mask of calls, little-endian with the earliest in bit zero. Compute G = ((C << 1) OR 1) AND NOT C for all first literals, and Z = NOT C. Fill Z with the indicator of an eight-literal window *ending at* each position using three successive intersections with itself shifted up by 1, 2 and 4. Then at distances d = 8, 16, 32 in order do

    G := G OR ((G << d) AND Z)
    Z := Z AND (Z << d)                omit the last one

After a distance d, G contains the first literal and offsets 8,16,…,2d−8 of each run. The test Z at a proposed destination asks that every one of the d positions after its source be literal. Two consecutive windows give the test at the doubled distance. At the end drop the positions immediately following calls, insert the calls instead, and discard positions at or beyond the group end. The resulting mask S is exact. For a group that starts in literals, position zero survives.

In the cheaper reader enumerate lowest set bits of S in order. Consecutive positions i,j including the group endpoint give the exact count j−i−C[i]. The alternatives neither test nor tokenize by the payload. Two vector pack operations per half produce the call bits and a byte tape. Only true literal positions will be kept. Take eight bytes starting at i+C[i] and keep the required low bytes with a mask. Get one premade high limb for that ID and XOR the null vector indexed by the count. The same [unaltered register](../representatives/PLAN.md) can now be used for checking and spelling.

There is also an exact way to find every count at once. Extract the low four bit planes of all start positions by PEXT of four constants under S. Shift each extracted word one bit down, inserting the corresponding bit of the group end last. Subtract the old planes from the new planes with initial borrows PEXT(C,S), one word per plane. The formula is safe modulo 16 since every result lies in [0,8]. This version still has to deliver one length per register in this consumer. It loses to the simpler enumeration.

## Price and scope

[Independent checks](check.rs) verify exact start masks and all widths on 2,417,150 calls to the checker including every pattern through 20 positions. On all 415,235 slabs of the 233 large blocks check the CRC, all instructions against the sequential reader given the same cuts, both serialized forms and libbzip2 bytes. Small blocks handled separately. [Receipt](check.txt). There are 6,791,823 instructions, 223,242 more than the preceding unconstrained parse. After checking, the dictionary, compact tags and literal tape with guards take 51,284,129 logical bytes.

[Harness changes](price.py) · [Raw](price.csv) · [Reduction](prices.txt). Same [VM price contract](../representatives/README.md). Thirteen shuffled rounds, ×1 large blocks only. Both versions pay for their own conversion and checking from ordered edited IDs. Neither pays to acquire the IDs yet. The same control binary run in this session is important given changes in VM performance.

| Test with donor headers supplied | Earlier ms | Slabs ms | Paired median |
|---|---:|---:|---:|
| Make, check, retain none | 73.346 | 33.428 | .4570 |
| Same, bit planes for widths | 73.346 | 42.242 | .5849 |
| Make, check and keep registers | 70.677 | 35.800 | .5132 |
| Make, check and keep compact form | 71.517 | 42.572 | .6133 |

Complete consumer with donor header preparation, spelling and ordered fold. Ordinary ID spelling and whole check 93.069 ms. Original register parser 128.244 ms. With slabs 93.187 ms, paired .9997, 7/13 ahead. The smaller form costs 108.745 ms, paired 1.1588, 0/13 ahead. The match for full registers is encouraging as a means of changing what is available before the output loan. It is no evidence of an elapsed gain. A real test must charge the segmented walk, acquisition, data lifetimes and earlier stages. The actual walk emits tiles of 32 per lane. Its boundaries, working set and exposure to order differ from flat 64s here.

Run `bash research/synthesis/slabs/replay.sh "$scratch" "$data"` on the same machine prerequisites as [representatives](../representatives/README.md), with an optional previous validation build directory. Use the same commands there for a fresh price and this directory's price.py to summarize it.
