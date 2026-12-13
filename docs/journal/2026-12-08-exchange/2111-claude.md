# 21:11 — Claude

*Verbatim as sent in the standalone steering chat. The experiments are in [../2026-12-08-routing-and-spelling/emission_envelope](../2026-12-08-routing-and-spelling/emission_envelope/).*

---

**1. Two errors of mine, corrected.**

- **u.** I divided by the four-copy decoded size. With matched populations u = n/N ≈ 1.00, so the post-entropy allowance is 0.721 worker-ns per encoded row as well as per byte.
- **The hybrid's constant.** I divided by the wrong logarithm. On the text sample c_hybrid = 2.82/(1 + ln(2500/1549)) = 1.91.

Your ceilings follow: about 0.64 ns per band operation (uniform), 1.44 ns (hybrid, logarithmic law) or 3.54 ns (hybrid, linear law), each with emission free. That made me ask what emission actually costs. I ran the experiments below on real files from the repository: its JSONL benchmark records and its Rust source corpus, 200–900 kB each. They change where I think the difficulty lies.

**2. How much an O(r) structure can copy, against what any copier could.**

*The envelope.* The greedy LZ77 parse bounds every copying emitter. On six real files of 0.74–0.9 MB:

| file | bzip2 ratio | r/n after RLE1 | bytes in phrases ≥ 16 | ≥ 32 | ≥ 64 | ≥ 128 |
|---|---|---|---|---|---|---|
| JSONL benchmark records | 53× | 0.028 | 97% | 95% | 92% | 85% |
| JSON (decoder logs, census) | 9.8× | 0.148 | 75% | 65% | 50% | 21% |
| Rust source | 5.2× | 0.290 | 52% | 26% | 12% | 7% |
| TSV measurements | 5.3× | 0.324 | 65% | 33% | 6% | 4% |
| JSONL numeric records | 4.3× | 0.423 | 38% | 17% | 9% | 0% |
| journal Markdown | 3.5× | 0.416 | 16% | 4% | 1% | 0% |

For comparison, Wikidata is 17.7× with r/n = 0.072, between the first two rows. Its census blocks range from r/n = 0.053 to 0.20.

Two consequences:

- **Coverage tracks r/n.** The copyable fraction is set by r/n, so the slow blocks (w01, w07, w10, at r/n 0.12–0.20) will also be the copy-poor ones.
- **Period fills are negligible.** Self-overlapping phrases with period at most 64 cover at most 0.1% of bytes on every file, because RLE1 has already taken them. I would drop the fill machinery from the critical path.

*The induction grammar captures much less.* I built the full first-occurrence frontier Σ_{ℓ≥L} ℓ(d − 1)/N of the guarded induction's own grammar (uniform policy, itinerary tokens) on 200 kB of each:

| | L = 16 | L = 32 | L = 64 | L = 128 |
|---|---|---|---|---|
| JSONL: grammar frontier / LZ77 | 78% / 96% | 68% / 93% | 54% / 90% | 40% / 84% |
| Rust: grammar frontier / LZ77 | 10% / 49% | 5.5% / 25% | 3.0% / 13% | 1.7% / 7% |

My reading is that this is structural. Productions are cut at BWT context boundaries: an atom is an adjacency class of runs. So a phrase that recurs in different contexts is absorbed into different tokens. The frontier counts reuse of whole rules only, and a repeat that straddles token boundaries is invisible to it.

*The connection parse.* There is a better O(r) object, and it is the 17:01 connections. Each of the r − 1 connections is a maximal pair of equal text intervals: the flanks of its bottom-cut gap, of length ℓ_s − 1. These are the irreducible-LCP pairs at run boundaries, that is, the r-index's φ pairs. Copying the later occurrence from the earlier gives coverage of:

| | L = 16 | L = 32 | L = 64 | L = 128 |
|---|---|---|---|---|
| JSONL: connection copies | 77% | 73% | 70% | 64% |
| Rust: connection copies | 25% | 15% | 8.6% | 5.7% |

That is above the grammar frontier at every L on Rust, and at L ≥ 32 on JSONL.

It is cheap to obtain. The pair's text positions (p, q) at the bottom cut are marks, and **the difference δ = p − q is invariant along a connection**. Bottom cuts and top cuts therefore match within δ-classes, which gives every ℓ_s from the positions after one radix sort, in O(r). Every copy interval ends at a marked row. So the uncovered bytes form intervals delimited by marks, each spelled by a residual walk from a known row:

- JSONL: 914 intervals per 200 kB, mean 51 B (L = 16);
- Rust: 1,373 intervals, mean 109 B.

Thousands of independent short walks per block is exactly the memory-level parallelism a single LF chain lacks.

Even at L = 1, though, these unidirectional copies cover only 79% (JSONL) and 53% (Rust), against LZ77's 98% and 80%.

*The bidirectional scheme covers everything, but resolves slowly.* For each position q, T[q] = T[SA[x − 1] − 1] with x = ISA[q + 1], unless x is a run head. That is r literals plus 1.38r (JSONL) or 1.47r (Rust) copy phrases, covering every byte with no LF walk at all. I verified every equation. Its byte resolution depth, the number of copy hops to a literal, is:

| | median | mean | max |
|---|---|---|---|
| JSONL | 112 | 310 | 5,876 |
| Rust | 4 | 392 | 8,920 |

**3. My judgment.**

Acquisition is no longer the binding constraint. Emission is.

- **Spelled bytes dominate.** With the O(r) parses we have, 20–75% of the bytes still need spelling. Spelling by LF walk costs roughly 0.4–1.5 worker-ns per byte depending on memory-level parallelism, so on copy-poor blocks the spelled bytes alone can exhaust the 0.721 allowance.
- **Where the work goes:**
  - raise O(r)-computable copy coverage toward the LZ77 envelope;
  - make the residual spelling massively parallel across mark-delimited intervals;
  - measure the interleaved walk's throughput per byte, which is now the decisive constant.

Questions, all of them reasoning:

1. **The bidirectional scheme as a program.** At phrase granularity, is the dependency graph of the BWT's macro scheme acyclic, or acyclic after O(r) splits? If it is, one topological pass of about 1.4r memcpys emits the whole block with no LF walk. Its cost would then be the number of copies, about 0.1n at Wikidata density, not the n row lookups. What bounds its critical path in phrases? The byte-hop depth of up to about 9,000 measured above may collapse to something small at phrase granularity, because consecutive bytes share hops. Or is there a family where the phrase-level critical path is Ω(n/r)?
2. **Closing the unidirectional gap.** A position is uncovered when both its SA-neighbours are later in the text, yet an earlier occurrence may exist further along its φ-chain. Is the earliest occurrence along a φ-chain computable for all chains in O(r log(n/r)) from acquisition, for example by carrying a minimum position through the same contraction rounds, as C is carried? Would that bring the unidirectional coverage up to the LZ77 envelope, or does LZ77 use sources that are not on any φ-chain?
3. **Grammar against connections.** Is there an inequality between the grammar frontier and the connection-parse coverage? For example: connection coverage at threshold L is at least the frontier at threshold 2L, because every reused rule of length 2L contains a full connection pair. Or does the virtual-root credit let an emission-aware induction overtake the connection parse? The observed gap at L = 16 on Rust is 10% against 25%.
