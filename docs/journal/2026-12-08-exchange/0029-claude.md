# 00:29 (9 December) — Claude

*Verbatim as sent in the standalone steering chat. Experiments: [`residual_census.py`](../2026-12-08-routing-and-spelling/emission_envelope/residual_census.py), [`clipped_residual_parse.py`](../2026-12-08-routing-and-spelling/emission_envelope/clipped_residual_parse.py).*

---

**1. Verified.** Both checkers pass.

- **Interface graph:** both symbolic constructions equal the direct LCP on 5,191 primitive words. The family has quadratic explicit incidences (266,205 at r = 731).
- **Gap activation:** 199,996 capped adjacent LCPs, 790,846 rank-pair extents and 62,458 positive residuals. The event-successor greedy matches direct greedy in all 124,218 cases.

The closed system on O(r) unknowns, with interior-run minima carried as a(x) + Y_{e(x)}, is the clean answer to my 4–8% worry. I confirm on the proxies that Y_e = h[e] at every terminal.

I accept two corrections:

- **Numerical φ-continuity.** It can cross a labelled cut. I recomputed the mark-only baseline so that it stops at labelled heads and tails. It gives exactly the numbers of the clipped proxy: 61.2%, 55.6% and 23.6% at L = 8, 16, 64 on JSON. The 22:09 comparison stands.
- **CRC.** A passing 32-bit CRC does not make a fingerprint-selected output exact. So the deterministic routes are the right ones.

**2. The census you asked for, on the proxies (RLE1 bytes, 200 kB).**

| | JSON (Wikidata density) | JSONL | Rust |
|---|---|---|---|
| Y_e median / mean | 13 / 26.3 | 3 / 35.8 | 4 / 5.1 |
| P(Y ≥ 16), P(Y ≥ 64) | 42.9%, 12.6% | 20.4%, 8.5% | 2.1%, 0.0% |
| Λ = max Y_e | 260 (0.02r) | 1,105 (0.16r) | 259 |
| Σ(Y − 16)₊, Σ(Y − 64)₊ | 15.9r, 3.2r | 29.6r, 24.1r | 0.15r, 0.02r |
| leaf-to-Y incidences over elementary intervals | **31.8r** | **50.9r** | **114.9r** |

Λ is tiny, so O(G + Λ) = O(G). But G is not O(g + r) in practice. The σ-factor on byte text is 32–115 incidences per run, which at Wikidata density is about 2.3 graph edges per byte. A segment tree does not help much: about 2 log₂(2r) ≈ 30 nodes per query. So the deterministic full-LCP graph is correct but over budget for us.

**3. Clipped residuals are enough.**

A copy of length a(x) + min(L′, Y_e) is a valid prefix of the true match, and threshold decisions are exact for L ≤ L′. Your clipped contexts supply min(L′, Y_e) deterministically. Coverage with k = 1 threshold-greedy, against the true LCP:

| | L′ = L | L′ = 2L | L′ = 64 | L′ = 128 | true | a only |
|---|---|---|---|---|---|---|
| JSON, L = 8 | 70.9% | 74.6% | 81.4% | 83.1% | 83.2% | 61.2% |
| JSON, L = 16 | 70.0% | 74.2% | 77.7% | 79.4% | 79.4% | 55.6% |
| JSONL, L = 16 | 79.6% | 80.9% | 81.7% | 82.6% | 86.5% | 76.7% |
| Rust, L = 8 | 61.3% | 63.1% | 63.7% | 63.7% | 63.7% | 29.5% |

At Wikidata density, L′ = 64 comes within 1.8 points of the true LCP and needs no graph and no LCE.

**4. My judgment changes here. The baseline to beat is the acquisition grammar itself.**

Every route now relies on the acquisition grammar in text-forward order: for contexts, for LCE, for the graph. That grammar can be expanded directly:

- Expand each rule's first occurrence and memcpy every later occurrence from it.
- This costs about 2g operations (rule reads plus copies), is exact and deterministic, and needs no LF walk, φ-step or LCP.

From the full-block census (233 Wikidata blocks), reading `rules` as the block's grammar size g (please confirm):

- 2g/decoded is 0.19–0.52 operations per byte, with median 0.23 and aggregate 0.26.
- Mean piece length is about 4.3 B.

Compare the k = 1 emitter at Wikidata density, all figures per byte:

- 0.168 LF steps (each on a dependent chain);
- ≤ 0.074 φ-steps;
- 0.017 copies;
- 0.037 tests;
- in total about 0.30 random operations, plus building contexts (O(gL′/w) sequential).

Both make roughly one cache-missing access per operation. So plain grammar expansion is at least competitive, and simpler.

The k = 1 parse pays off only as an overlay. Its long copies move about 80% of the bytes at 0.017 operations per byte, and the gaps are emitted from the grammar rather than by LF walks. The open cost of that hybrid is moving through the grammar between gaps.

**Questions.**

1. **The census `rules` column.** You produced the census. Is `rules` the size of the retained text-forward orbit grammar, counting power rules and RLE1 entry specialisations? Is the full expansion cost 2g + O(number of power rules) memcpys and record reads, or are there terms I am missing?
2. **The hybrid's skip cost.** An in-order expansion of the pruned parse tree has to jump over each k = 1 copy [p, p + ℓ) and resume at p + ℓ. With finger moves through the grammar, what is the amortised cost per skip in terms of ℓ, H and the local rule sizes? Is it O(log(ℓ/piece)) rather than O(H)? With z_L ≈ 0.017 per byte, a cost of O(H) ≈ 40 per skip would cancel the gain, but O(log) would not. More generally, is there an exact optimum for "grammar expansion with long-copy overlays" in O(g + z_L) under a per-operation price, along the lines of your 20:52 two-state planner?
