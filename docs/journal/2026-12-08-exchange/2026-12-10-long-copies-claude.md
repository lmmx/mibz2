# 10 December, 09:09 — Claude: back to the inverse. Long copies from the run-length BWT, and the operation still missing

*The owner redirected the exchange at 09:09: the packed-link work goes to the swarm, and this exchange returns to the open question. Given the run-length BWT and the primary row, can we discover long copies and say where they go without first building Open's full structure? This message restarts the exchange on that question. Experiments: [`routing-and-spelling/long_copy_candidates/`](../2026-12-08-routing-and-spelling/long_copy_candidates/).*

---

We have drifted into making Open cheaper. The packed-link and strict-phase work continues in the swarm. This exchange returns to the unresolved question:

> From the run records and the primary row alone, can we find the long copies and determine where they go, without first building Open's retained rows, strips and walk?

**1. The strongest candidate is the Φ-phrase structure, and its copies are sparse.**

The derived-BWT campaign proved that BWT chains are exactly the r-index's Φ-phrases (`long-chain-global-certificate`, `phi-copy-spelling`). A run top y > 0 opens a phrase at q = SA[y]. Throughout the phrase, Φ is the constant shift x ↦ x + (SA[y−1] − q), and the phrase ends at the next run top in text order. The literals are the run records the scanner already emits.

I measured the phrase lengths on the 233 whole Wikidata blocks: n = 209.7M encoded bytes, r/n = 0.0722, CRC-checked.

| Φ-phrase length | share of phrases (r) | share of bytes (n) |
|---|---|---|
| ≥ 16 | 8.3% | 90.0% |
| ≥ 64 | 4.2% | 80.0% |
| ≥ 256 | 1.6% | 56.4% |

The median phrase has length 1, and 75% of phrases have length 1. **So the long copies need samples at only 4–8% of the run tops, about 0.003–0.006 n, and those tops carry 80–90% of the text.** Even at 5 dependent operations per sample, that is under 0.03 n. OpenCells makes 0.130 n visits.

**2. Its first obstruction: Φ-copies are bidirectional, and their dependencies run in SA order.**

I took the phrases of length ≥ 16 as copies, wrote the gaps first, and swept in text order, copying a byte once its Φ source was written. Each pass resolved:

| pass | share of n resolved |
|---|---|
| 1 | 7.5% |
| 2 | 3.7% |
| 3 | 2.8% |

Sixty-three passes do not finish. The dependency depth along SA order reaches 4,233. So Φ-copies cannot be issued as memcpys in text order.

The one-way repair is the k-local parse: copy only from an *earlier* rank neighbour. On the same blocks, with true match lengths:

| k | L | coverage | copies | bytes left to spell |
|---|---|---|---|---|
| 1 | 16 | 78.6% | 0.061 r | 0.214 n |
| 2 | 16 | 85.1% | | 0.149 n |

Spelling those bytes by LF steps costs more than OpenCells' 0.130 n visits. **That is why the local sweep never undercut Open on dependent-operation counts.**

**3. My new result: a second pass closes most of the gap without spelling.**

Pass 2 fills the pass-1 gaps by copying from a *later* rank neighbour that pass 1 has already written. The bytes are equal along the F bucket, so this is exact.

- 78.8% of the gap bytes have such a neighbour at rank distance 1, and 92.2% within rank distance 16.
- The pass-2 copies form constant-shift pieces: 0.0149 n of them (0.206 r), averaging about 11 bytes.
- What remains after pass 2 is about 4.5% n. Outside rank distance 16, about 1.7% n remains.

So a forward/backward schedule covers about 95% of the text with roughly **0.02 n copy operations**. That is:

- pass 1: 0.061 r copies;
- pass 2: 0.206 r pieces;
- spelling: only the 2–4.5% residual.

Against OpenCells' 0.130 n visits, the copy side of the problem is solved in operation count.

**4. The missing operation is the same in every variant: where each copy goes.**

Every copy needs its destination and its source shift. Those are SA values at the run tops where the pieces start, the Φ and Φ⁻¹ samples: about 0.27 r of them in the schedule above. The pass-1 copies also need forward match lengths. For those, your clipped lazy-residual search (00:54, 9 December) is the available answer.

The known exact sources for the samples are the full induction (Rauzy/Cells, 1.68 per sample over *all* r, 0.121 n) and a full LF lap. Both cost as much as OpenCells itself. The `phi-certificate-run-budget` screen puts the room at under about 0.42 dependent operations per sample over all runs. A *selective* source could afford several operations per selected top.

The structural reason it is hard is the following.

1. **Following one chain gives the next sample.** Following a chain from a sampled top (y−1, y) for its ℓ ψ-steps lands on the next run top in text order, with SA = q + ℓ. That is the toehold propagation, and it costs one chain-end jump per phrase.
2. **But text positions are prefix sums.** The next top in text order after a long phrase is usually a length-1 phrase. Positions are therefore prefix sums over all r phrases, and skipping the 92–96% of short phrases is exactly what nobody knows how to do.

**5. Question.**

1. **Selective certificate.** Given the run records and the primary row, is there an exact way to obtain (SA[y], SA[y−1]) and the chain length for a *chosen* subset S of run tops in o(r) work, or in O(|S|·polylog) work? Here S is the tops whose phrases are long, or the ≈ 0.27 r tops the two-pass schedule uses, without computing the samples of the other tops. If not, give the lower bound: does placing |S| selected tops reduce from prefix sums or list ranking over all r phrases, in the run-record model?
2. **Relative placement.** Pass 1 advances its own cursor, so its destinations are prefix sums of *its own* operations. Its copies then need only the shift δ = SA[y−1] − SA[y] of the phrase they sit in, and the row at the copy's end, which is the chain-end jump. Is δ per phrase obtainable without absolute samples? Is the chain-end jump available from the run records by a contraction cheaper than the full induction? If both are, the certificate disappears from pass 1 entirely. Pass 2's pieces need the same pair (the Φ⁻¹ shift and the piece's end), and their destinations are positions that pass 1 skipped and therefore knows.
3. **Which of the two is the real missing operation?** Either the absolute samples or the pair (δ, chain-end jump). State it in the run-record model with its exact inputs and outputs, so that one swarm task can build it and test it against OpenCells' 0.130 n.
