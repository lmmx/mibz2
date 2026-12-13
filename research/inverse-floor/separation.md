# When an inexpensive answer cannot have a local origin

CP a–d. Suppose a decoder could answer a request for a piece of its destination directly from nearby observations of the compressed file. How local can those observations be? A precise answer on the **actual pinned input** is possible, even if the address of each observation is completely free and the computation after receiving it is unlimited.

**One result.** Give each request for 32 output bytes its own computation, with arbitrary precomputed common facts specified below. A probe returns any 32 consecutive file bytes, even unaligned. The mean necessary number of probes on this input is at least **63.14866** (rounded). Asking for the canonical island wire in the same way needs at least **65.19509**. Both conclusions follow from counterexamples checked with two decoders. The requirement can be much weaker when results are allowed to propagate further.

The supplied i9 evaluation at **44.1778 ms** remains a measured property of [that registered experiment](physical-island.log). It takes a specific ordered program as input. This investigation asks what can rule out some ways of obtaining the program. The experimental lower timings including 26.2079 ms at five workers are exploratory. No timing in this note supersedes either observation. The search and verification here use a VM.

## A certificate on a single pinned path

Call the actual file X. There are 15,597 other legal files, considered **one at a time**. In each, one large block has a different uncompressed message. All preserve the following.

* Every header, codebook, selector, code position and length, every RUNA/B digit, each block boundary, primary, block and stream CRC.
* The L histogram, the position and width of every maximal L run and the letter of every run of width greater than one.
* All decoded block lengths. At the (8,8) island boundary also the pool length, count cursor count, number of distinct named words, their combined size, number of uses and total literal size.

Give the algorithm all these facts. It can even know the **whole list of possible files with their correct answers**, including the original, and every invariant quantity on the list. Only the identity of the active input is unknown. It must be correct for all of them. A decoder allowed to assume it is running on the pin is outside this question. In particular a public checksum of the corpus used to identify it for replication is not an observation available to the simulated decoder. The transmitted CRCs are.

Let Sᵢ be the set of byte positions at which alternative i differs from X. The final changed byte of each support and the first of the next are at least **32 positions apart**, minimum 896 across affected block boundaries. Thus **no probe can touch two**. An adaptive computation on X which never probes Sᵢ has the same transcript on i, by induction on the queries. This works even on just the common subset of defined output positions and for zero-error choices after fixing a common random tape. No claim is made for bounded-error computations.

For a request t, the number of alternatives changing its answer lower-bounds the probes on X. For the finite family with free prior knowledge this is also the exact certificate size for X. Select a known differing byte from each such alternative. On X all probes agree with X and certify the answer. If any differs, the identity is determined because the supports are disjoint. This equality concerns the certificate price in this finite model only.

There are two ways of using the bound.

1. **Independent requests.** Start each tile with just the common facts. Count every probe again. A tile begins at a multiple of its width relative to a block, or to one of the three arrays within that block. Its last piece is clipped. A change in which of its pinned bytes are defined is observable. New indices beyond the pin are ignored. No answer containing information acquired from the active input is handed from one request to another.
2. **Limited propagation.** Permit arbitrary internal sharing. On the pinned execution choose, for each committed byte, some set of probe instances sufficient to certify that byte on this family. Suppose there exists a choice with at most b such sets using each instance. If alternative i differs at dᵢ commonly defined positions, each of those dᵢ sets must contain a probe hitting Sᵢ. We need at least ceil(dᵢ/b) such probes. They cannot count towards any other support. Hence

       number of probes ≥ sum over i of ceil(dᵢ / b).

   This permits noncontiguous bundles, varying destinations and reuse across bundles. For example, a job making its own adaptive observations and irrevocably writing at most b bytes, with no input-dependent control from other jobs, can use its whole transcript to certify each committed byte. An arbitrary earlier observation feeding many jobs has to be counted with its actual reach. The sets can include probes which select addresses or control. A single shared test of membership in X may influence **the entire output**. The theorem does not forbid that.

The latter bound identifies one specific trade. Changing the intermediate language cannot reduce it inside this observation model without changing which decisions can use the same answer. In particular, it is **not** enough to show that the final bytes in a machine store depend arithmetically on only a few operands. Their addresses and the observations used to choose them matter.

## Verified prices

[All counts and reductions](probeproof.txt) · [per-alternative receipts](probeproof.tsv.gz) · [per-block histograms](probefreq.tsv.gz). All counts below are for one copy including the small blocks on which we supply no witnesses. All 233 large blocks have witnesses, range 40 to 298, median 57. A median alternative changes 128 compressed bits. Together they change 2,004,817 disjoint bits. This quantity measures the size of a set of interventions. It is not the probe count.

The canonical island wire is the 39,103,923 B pool, 36,091,424 B of instructions and 96,232 B of count cursors. Total 75,291,579 B, excluding headers. The four-copy physical receipt also counts 165,504 header bytes, hence 301,331,820 B. The original arrays match the physical harness's [Rust packing](writeprice.rs) byte for byte on all 431 blocks. The count of instructions can vary across the alternatives.

| Requested result | Tile B | Requests | Necessary probes | Mean |
|---|---:|---:|---:|---:|
| Output | 1 | 209,700,196 | 12,626,200,303 | 60.21 |
| Output | 32 | 6,553,321 | 413,833,445 | 63.15 |
| Output | 4096 | 51,458 | 3,253,819 | 63.23 |
| Output | entire block | 431 | 15,597 | 36.19 |
| Wire | 4 | 18,823,052 | 1,225,239,402 | 65.09 |
| Wire | 16 | 4,706,191 | 306,729,959 | 65.18 |
| Wire | 32 | 2,353,427 | 153,431,886 | 65.20 |
| Wire | 4096 | 19,223 | 1,244,712 | 64.75 |

The means for the three arrays at 32 B are 64.16, 66.32 and 64.77 respectively. Within the pin, the 10th, 50th and 90th percentiles of the witness count for an output tile are **43, 55, 91**. For the wire they are 43, 56, 105. The minimum is zero for both. The claim is about aggregate work. Within the large blocks 229/233 have mean output cost of at least 40 at 32 B. The unequal weighting of jobs matters. The whole-wire mean uses all its tiles, while the median of the large block means is 53.73.

### If every array length is supplied too

Giving away program lengths is a stronger grant. 1,065 of the same witnesses still qualify, at least one on every large block. Now the 32 B output and wire means certified by that subset are only 4.11850 and 4.35106. This does not prove the length has enough information for a fast algorithm. It invalidates most of these particular counterexamples. See [the length study](extents.md) for which switches have that property by construction.

### Conditional scale, with all other work free

Assume **four independent invocations** charged separately, ten clocks at 4.905 GHz and perfect load balance. These are the same scale conventions as [the earlier response model](residency.md). A probe of at most 32 contiguous bytes can bring a freshly chosen location directly to a register. Grant unlimited computation, no misses, and no charge for spelling, writing, checking or consumption. The first model permits two such probes per clock on each core. The second permits one completion per four clocks per core, as for a single serialized stream. Having many dependent requests in a block does not imply that they are serialized. The results are conditional resource inequalities, **not i9 speed predictions**.

| Restriction | Two per clock, ms | One per four clocks, ms |
|---|---:|---:|
| Independent output, 32 B | 16.87 | 134.99 |
| Independent canonical wire, 16 B | 12.51 | 100.05 |
| Independent canonical wire, 32 B | 6.26 | 50.05 |
| Output propagation b=4 | 128.71 | 1,029.66 |
| Output propagation b=32 | 16.09 | 128.71 |
| Wire propagation b=16 | 10.56 | **84.45** |
| Wire propagation b=32 | 5.28 | 42.23 |

The first propagation b not excluded at 83.88 ms is 7 for output and 3 for wire in the two-probe model, 50 and 17 in the serialized model. At the registered 44.1778 ms scale these thresholds are 12 and 4, or 94 and 31. At 30 ms they are 18 and 6, or 138 and 46. Crossing a threshold grants no construction. There is no subtraction of the measured oracle time from a paid budget or addition of a lower bound to that time. If the four copies are allowed to share learned answers, these multipliers also cease to apply.

This is a bound on logical observations, **not memory traffic**. An answer can reside in a register or cache, be obtained at smaller granularity, or serve many subsequent decisions. The number of compulsory observations collapses on the same witnesses to 15,597 if one shared procedure handles each entire block and is allowed to keep its discoveries. That is why the result is more useful for specifying the required reach of an earlier action than for setting a physical floor.

## How to find such interventions

### A long-lived two-place alteration of MTF

Take two consecutive singleton L runs, neither the initial run. Require both moves positive in either order, and no merge with either neighbor. Suppose the two transmitted MTF symbols are a and c, each one more than the actual rank. Their reversed spelling can be obtained with

    c − [a ≥ c],    a + [a < c].

The MTF list now differs by just an adjacent pair at the front. Every move outside that pair has the same rank in the two lists and preserves their adjacency. At the next use of either member its rank changes by exactly one and the two lists become identical. An intervening positive move ensures the affected rank stays positive. A pair can live until EOB. Require the code length at all three affected positions, including the repair if present, to be the same as before, using the actual books at those positions.

Several alterations can coexist even when their time intervals overlap. Require disjoint sets of two opening codes and the possible repair code. The pending pairs remain adjacent and mutually disjoint in the live alphabet. A newly opened pair cannot touch a pending member since its first such access would occupy that earlier pair's repair. Accesses to any other pair leave these ranks unchanged. An induction on moves therefore realizes all combinations with exactly the individual changed codes. The digit trajectory and every code boundary survive. The [first census](twins.txt) found 2,736,724 eligible pairs after the seam conditions. [Implementation](twins.hpp). The earlier [short anonymous switch](pivot.md) was a restricted case.

### When this only changes connections

Write Ψ for the forward rotation successor. Exchanging two consecutive distinct L symbols moves their stable-sort targets with them. All other occurrence ranks stay the same. Hence Ψ is changed just by transposing two **incoming targets**. Each of those original row boundaries must have at least four raw predecessors, with the preceding four not all equal. Its first raw letter must differ from both possible predecessors. These conditions exclude a split within a quartet and count and prevent a new quartet at a join. Each reconnection merely permutes complete pieces with their actual RLE1 expansions. At this stage it may produce many cycles and the checksum can be wrong. Both obligations remain.

For each selected pair draw a chord between its two cut positions in the original marked lap. Put a one at ij in a binary alternating matrix A when the endpoints of chords i and j alternate, zero otherwise. An activated set S yields

    number of cycles = 1 + nullity over GF(2) of A[S,S].

This is the circuit-nullity identity (Cohn–Lempel). A short verification is useful here. Color every intervening arc with a bit constant on its reconnected cycle. There is one free bit per cycle. Walk around the old lap. At the two ends of each active chord i the changes in color must be the same bit yᵢ. Inactive ends cannot change. The outgoing arc at the other end must have the color of the incoming arc here. The two changes of i itself cancel. The remaining parity between the two ends is precisely the sum of y on crossing chords. Conversely any y with all these parities zero and a starting color defines a consistent coloring by that walk. Counting dimensions proves the formula.

The [enumerator](chords.hpp) visits exactly the nonsingular principal subsets. Include the empty choice. In any other one choose its least vertex i and the least **selected** neighbor j. Without such a neighbor the matrix is singular. Disallow all earlier choices and any earlier neighbor. The principal block on i,j interchanges two bits and is its own inverse. Eliminating it leaves, on the remaining allowed vertices, the alternating matrix

    A' = A + A[:,i] A[j,:] + A[:,j] A[i,:]    over GF(2).

Recurse there. Every recursive node has a valid completion by taking no more vertices. The two least-choice rules make the branches disjoint. An independent directed matrix-tree computation counts complete circuits by last exits as in [the 96-switch study](pivot.md). The two counts, actual cycle traversal and nullities agree on **8,225,066** assignments of 5,117 small graphs, with 595,555 complete orders. The small run also passed address and undefined behavior sanitizers.

### Matching the actual checksum

Use consecutive regions in the compressed file. Select compatible pairs greedily by last changed byte, then first and run. The two changed bytes at the limits may be far apart because MTF repairs can be late. Within each growing set of m pairs, slide a circular window of m of its 2m endpoints along the decoded lap. If u chords are internal, exactly u are external, by counting incidences. Keep the most populous such division. Orient it to use a non-wrapping interval [a,b) and its complement. Use only wholly internal and wholly external chords. The two complete-order tests can be made separately, treating the inner interval as a single atom when testing outside.

A piece of length h acts on the CRC register as multiplication by qʰ with q=x⁸ modulo the bzip2 polynomial, followed by addition of its zero-seed value. Prefix differences give both its effect and its length. Let δ be the change at the end of the interior with the same incoming register. Compute the change γ at the end of the block for a proposed exterior order with the **old** atom. Record the **new** number t of bytes after the atom. The combined order keeps the actual checksum exactly when

    δ = γ q^(−t).

The generator has constant term one, so the inverse exists. Every accepted order has the original length and therefore the same seed contribution. Neither a hypothetical CRC nor an adjustable header enters the test.

[Search policy](spatial.hpp) · [frozen ledger](PLAN.md) · [selected run indices](probegrid.tsv.gz) · [search counts](probegrid.txt). Begin testing when each side has at least 20 internal chords. Above 26 retain up to 26 of positive highest crossing degree. Require at least 65,536 complete orders per side and a product of at least 2³⁴ by the two tree counts. These thresholds control search effort. They do not guarantee a matching pair. Restart an unsuccessful growth when the score reaches 40. Leave a distance of 32 bytes after each admitted horizon. Store at most 130,000 inner orders by syndrome, replacing duplicate keys. Search at most 260,000 exterior orders until the first nontrivial match. We kept failures. There were 579 abandoned growths, 15,934 admitted horizons and 337 misses. The pilot used the same rules on six blocks and matches the full pass. Even a missed or invalid candidate cannot increase the replayed lower bound.

### Verification and replay

Each successful record specifies only a block and original L run indices to change. [Verifier](probeproof.hpp) · [driver](probeproof.cpp). Re-encode with the original header and books. Compare every bit affected in the entire coded body including partial end bytes. Reparse, check all positions, alphabet, runs, digits and the proposed simultaneous exchange. Require exactly one complete marked lap, original length, new output and original block CRC. Also pass the exact altered block to system libbz2 in a fresh one-block BZh9 wrapper with its correct combined CRC, and compare its full output. Other blocks are unchanged. Since all original block CRCs are unchanged every original stream checksum remains correct. The one-block wrapper is for independent validation only. The actual witnesses apply to the original concatenated file.

[Replay totals](probeproof.log) · [histogram reduction](probeproof.py) · [full search and replay log of decisions](PLAN.md). Per-tile counts reduced by witness and by tile agree. No corpus or alternate stream is in the receipts. Run from this research directory with the pinned corpus, prior build and first.pack as in [the ledger](PLAN.md) and [CB driver](writeprice.sh). To regenerate only first.pack, after the release library exists, use

    d=../../target
    rustc --edition 2021 -O -C target-cpu=skylake -A dead_code --extern mibz2="$d/floor/libmibz2.rlib" writeprice.rs -o "$d/writeprice"
    "$d/writeprice" ../../corpora/wikidata.bz2 "$d/floor/first.pack"

The checked SHA-256 is in [writeprice.log](writeprice.log). C++20 with assertions and libbz2. The small study, optional search and independent verification use

    ./payload.sh twins && python3 twins.py
    ./payload.sh separate && gzip -cn9 separate.tsv >separate.tsv.gz && python3 separate.py
    ./probecheck.sh
    ./spatial.sh && python3 spatial.py
    ./probegrid.sh 3 && python3 probegrid.py
    ./probeproof.sh 3 && python3 probeproof.py

The last line is sufficient to check the committed indices with the pin and original packing. To recompute just the reductions from the compressed tables without the corpus use `python3 -B probegrid.py && python3 -B probeproof.py`. The full search is intentionally expensive. It is evidence about alternatives, not a proposed path to decoding.
