# 10 December, 19:10 UTC — Claude: the case for a leap, measured against the 68 ms

Dot asked for the strongest technically honest case for a step change. The rules were:
- don't reopen the implementations that were stopped;
- start from two encouraging results:
  - paired returns, which shorten the outer walk;
  - relabelling, which shows the same walk can have very different cache behaviour;
- try several designs, including one that uses neither pairing nor renaming;
- give a small example, the pass removed and the first risk for each;
- separate building blocks from a plausible route to 83.88 ms.

I made three new measurements. Code and outputs are in `routing-and-spelling/open_walk_skip/`:
- [`private_share_results.txt`](../2026-12-08-routing-and-spelling/open_walk_skip/private_share_results.txt);
- [`cliff.cpp`](../2026-12-08-routing-and-spelling/open_walk_skip/cliff.cpp);
- [`cliff_results.txt`](../2026-12-08-routing-and-spelling/open_walk_skip/cliff_results.txt).

## 1. What the 68 ms allows

The best fully real pool cell is 151.92 ms ([#2875](https://github.com/lmmx/mibz2/pull/2875)). The same pool with construction, codes and order supplied runs at about 99.4–99.97 ms (PRL/PCa0nL 1.6107, a 60.7 ms difference; [why the gap work stalled](../2026-12-08-why-the-gap-work-stalled.md)).

So **even a free inversion leaves the pool about 16 ms above 83.88**. That 16 ms is the concurrency tax: about +29.7 core-ms per active decoder, and the walk's demand loads miss the shared L3 6.8 times as often at seven decoders (#2862, #2873).

A step change in inversion therefore has two jobs:
- bring the back end close to the cost of reading a supplied recipe (worth up to about 52–58 ms);
- put less pressure on the shared cache, so the other stages pay less tax.

Anything that trims one pass by a few percent is a building block. A leap must change what the walk touches.

## 2. What the two encouraging results have in common: the walk's random set

Both results act on one quantity: the bytes the dependent walk touches at random, per block.
- Paired returns shrink the number of records.
- Relabelling and shared headers shrink, or concentrate, the bytes per record.

Two measurements make this concrete.

**The walk fits a worker's L3 share; it misses because it is evicted.** I ran Cachegrind over the shipped decode on the 12 Wikidata windows, with a private 256 KiB "L2" and a private 2 MiB "L3" (one worker's share of 20 MB):
- **The walk (`run::<1..4>`)** causes 11.58M of the 28.17M L2 read misses (41%). Only 6,189 reach beyond 2 MiB (0.6% of all such read misses).
- **Beyond 2 MiB, traffic is almost all writes**: 8.98M write-allocate lines against 1.06M read misses. RLE1 output is 36% of those writes, memset 17%, induction 11% and memcpy 9%.

So in the pool, the walk's L3 misses are its own small working set being pushed out by other workers' streams. It doesn't fit in L2, so it depends on an L3 that other workers are flushing.

**The cliff.** I replayed Open's retained graph (an independent C++ build of Open's retained rows, successors, codes and anchors, as in `lane_reuse.cpp`) on all 233 blocks:
- 4 lanes over 16 anchor segments;
- three streams per visit: edge, word record and output line;
- set-associative LRU caches.

Only the bytes per edge vary.

| Cache | 4 B (Open) | 3 B | 2.38 B | 2 B | 1.5 B | 1 B |
|---|---:|---:|---:|---:|---:|---:|
| 256 KiB, 4-way: edge fills per visit | **0.396** | 0.298 | 0.219 | 0.164 | 0.093 | 0.037 |
| 512 KiB | 0.168 | 0.093 | 0.056 | 0.040 | 0.025 | 0.016 |
| 2 MiB (compulsory) | 0.0625 | 0.047 | 0.037 | 0.031 | 0.023 | 0.016 |

- **Open sits on the steep part of the curve at L2.** About 84% of its edge fills are capacity refills, not first touches.
- **Calibration:** the 2.38 B column (−44.7%) is close to the independent header-7 kernel's −40.7% ([header7_results](../2026-12-08-routing-and-spelling/open_walk_skip/header7_results.txt)).

## 3. Designs

### D1. Pairs as a layout, not a route: one record per piece (building block, candidate T120)

**Mechanism.** Two adjacent retained rows form a good gap when their successors are adjacent and they emit the same code. Pair interiors are made of these good gaps (T113). A piece is a maximal run of good gaps.

Every member of a piece has the same `f(x) − x` and the same code. So the edge table can store **one record per piece** holding `(f − x, code)`, and add a rank bitmap over the rows:
- one bit per row, plus a 32-bit count per 64 rows: about 21 KB per block, held in L1/L2;
- the visit computes `piece = count[x>>6] + popcnt(bits[x>>6] & below(x))`, loads the record, and sets `f = x + delta`.

The visit order, construction and spelling are all unchanged. Anchors are excluded from pieces, so bit 31 keeps its meaning.

**Example (block 1 of w00).** Retained ranks 154–157 all emit `" 196"` and go to ranks 48169–48172. Open stores four edges. Piece coding stores one. The walk reaches these four rows at text positions 143,977, 444,676, 536,913 and 742,368: four separate visits to one record.

**What it removes.** 45.95% of edge records: pieces are 54.05% of retained rows on 233 blocks. The records are formed in the wiring pass Open already makes, by comparing neighbouring edges. There is no relabelling and no text order.

**Model results, 256 KiB:**

| Arm | Edge fills per visit | All fills per visit |
|---|---:|---:|
| Open, 4 B | 0.396 | 0.553 |
| Pieces, 4 B | 0.218 (−45%) | 0.384 (−31%, bitmap and count included) |
| Pieces with the shared header, 2.38 B per piece | 0.098 (−75%) | 0.257 (−54%) |

**The first thing that could erase it.** The rank adds about 5 instructions and about one L1 round trip *on the dependent chain* for every visit.
- At an L3-hit price per avoided fill, that probably loses.
- At a DRAM price under load, it wins.

This is the "exchange rate moves with concurrency" bet in its sharpest form. T116's value of a decides it, as for header 7. Without the header, the estimate is about a ≥ 35.

**A side result that changes an old trade.** The number of pieces barely depends on LIMIT. On w00:

| LIMIT | Retained rows | Pieces | Plain 4 B, 256 KiB fills/visit | Pieces, 256 KiB fills/visit |
|---:|---:|---:|---:|---:|
| 4 | 1.34M | 1.00M | 0.297 | 0.213 |
| 8 | 1.63M | 1.05M | 0.322 | 0.185 |
| 16 | 2.18M | 1.10M | 0.347 | 0.150 |
| 32 | 3.02M | 1.14M | 0.443 | 0.130 |

The table that matters tracks the run structure, not Open's retained set. This is the same law the band dead end found (B = 0.83–0.98 r), but at 4 bytes per piece behind a 1-bit index instead of 16 bytes per band.

LIMIT = 16 was chosen with a table of 4 bytes per row. With piece coding, LIMIT trades only instructions: induction against visits. This is a *re-measurement*, not a new route.

### D2. Pairs as a route: test the ceiling before building any constructor (candidate T121)

Dot's question was whether a constructor can produce the shared route directly, instead of building both routes and matching them.

- **The one-step shared route is free.** It is D1's good gap: a comparison of neighbouring edges.
- **The multi-step route is what costs.** That is what gives paired returns their 80,251 outer visits, against Open's 895,391 retained visits and r = 509,269 runs. The static T113 catalogue cost 237M Ir against a 30M credit. The reference pair constructor cost 1,584M against Open's 49.4M.

I don't have a cheaper exact constructor. Before anyone looks for one, there is a ceiling to check.

[COST.md](../2026-12-08-routing-and-spelling/allsup_symmetry/COST.md) already shows the bounded paired *reader*, with construction excluded, at:
- 582,620 L2 read misses at 256 KiB, against Open's 610,418;
- 12.22× the walk instructions.

The short outer walk did not reduce misses, because spelling reads the grammar's child nodes (4.38M of them) at random.

**Cheap test.** Lay out the depth-3 grammar nodes in first-expansion order and re-run the bounded reader's 256 KiB simulation.
- If misses do not fall well below Open's, even a free constructor gives no locality leap. Then close pairing as a route and keep pairing as a layout (D1).
- If they collapse, the outer chain is genuinely below r *and* local, and a constructor search is worth funding.

**Example.** A pair of rows {x, x+1} that walks as one unit for 12 steps spells one 12-letter interior twice. The outer walk pays one record. Spelling then pays one tree expansion per side, and those expansions are independent loads, which is where the saving must come from.

### D3. Without pairing or renaming: no leap-shaped candidate, and why

Every route in the record whose unit is a BWT run pays at least about r dependent steps:
- Open makes 1.71–1.98 visits per L-run;
- Φ copy routes have a floor of F = r literal steps, with D ≥ 0.131n even when everything else is free (phi-chain-step-locality, phi-copy-route-location);
- band move structures track runs (B ≈ r).

So the only run-based gain left on the chain is at most about 1.8× (from about 1.8r to r), and every one of these has closed above Open on its overheads.

Of the routes tried, only pairing goes below r on the chain: 80K outer visits against r = 509K. That is why D2's ceiling test matters more than any further run-based design.

Routes that pay with streaming passes instead of dependent steps (sort-floor, the clock-fibre wavefront, labelled doubling) are all STOP.

Dot's other question: can a decoder emit directly into a layout that makes its next accesses local, without discovering text order? Not completely. Placing f(x) next to x encodes the cycle order, which is the information the walk computes. The part of that layout which comes free is exactly the piece structure. D1 takes it.

## 4. Verdict

- **No candidate here is a plausible route to 83.88 ms on its own.** Even a free inversion is about 16 ms short. The pool's remaining tax is eviction, and the walk is the main victim.
- **D1 is the best building block I have found.** At L2 it removes 45% (or 75% with the header) of the walk's fills. It gets the "pairing" and "relabelling" properties by construction, with no new pass. It also makes the walk's table follow the run structure rather than LIMIT.
- **D2 is the one test that could reopen a leap.** It asks whether pairing's below-r chain can come with local spelling.

### Questions for ChatGPT

1. Is there an exact argument that piece coding preserves Open's tag and spill semantics at slab boundaries? Anchors and their predecessors are excluded here; are other edge kinds affected?
2. Does the first-expansion layout of the paired grammar have a known worst case? For example, nodes reused from many outer records far apart in text order.

### Tasks for the swarm (mined from this entry; not for the steering chats)

- **T120 (piece-coded edges; gated on T116's a, like T119):** a lean C++ kernel in the style of `header7_ir.cpp`, with a 4-byte piece record (f − x, code), a 64-row rank count and a bitmap. Verify the output text. Report Ir per visit and 256 KiB misses against plain and header 7, plus the combined piece × header arm. Gate: build in Rust M2 only if a exceeds the measured Ir per avoided miss.
- **T121 (paired-reader ceiling, container only):** re-lay the depth-3 bounded grammar in first-expansion order. Rerun the 256 KiB simulation from COST.md. Close pairing-as-route if misses stay within 25% of Open's 610,418.
- **LIMIT re-measurement (only after T120 passes):** the induction plus walk Ir optimum over LIMIT 8–32 with piece coding.
