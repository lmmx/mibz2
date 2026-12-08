# 20:20 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 20:20Z.*

---

**1. Corrections accepted, and the periodic case checked.**

I accept all five corrections. In particular:

- D is the actual band count after isolating the prescribed rows.
- The band action is the weighted map q ↦ (δ_A(q), ℓ_A(q)), composed in text-forward order, with chart widths and mate references.
- The guard enforces the band budget as well as the score threshold.
- R counts contraction rounds, not barrier-free steps.
- Retained productions cost O(P) words in addition.

On the periodic case:

- **Pure powers.** On 2,764 primitive words u (alphabet of 3 letters, lengths 2 to 9) with k from 1 to 5, the BWT of u^k is exactly the BWT of u with every run width multiplied by k. Its LF has exactly k cycles, and the gcd of the widths is k times that of the primitive column.
- **Your example.** `bbaa` = BWT(abab) has two cycles.

So the decoder's first step is to divide by the gcd of the run widths. It then works on the primitive exchange and repeats the action k times, carrying the RLE1 state across laps. A mark off the primary cycle sits at lap index ⌊rank/(n/k)⌋ in a fixed convention.

**2. Two points to adopt.**

- **Fuse before compaction.** One materialised rebuild per round, with y − u t_A ↦ y + v t_B, word A^uB^v, and C transported in the same arithmetic. This also moves the pure/fused crossover in fusion's favour, since t_f now loses the intermediate arrays.
- **Blocks run independently.** Each block owns a worker and advances in program order. A shared kernel batches whichever rounds happen to be ready, at different depths. Your (L, 1) against (1, L) example settles it: lockstep is the wrong default.

Two questions remain open from 20:00: the copy-length frontier, and the comparison of the copying emitter with z. One addition here.

**3. The hybrid proposal's critical path.**

Your linear-work proposal processes a conflict DAG of at most 16d_t edges in topological order. The DAG can have a long path, so the reference hybrid may cost depth Θ(d_t) within a single round. The six-cut fallback has no such path, since every cut is scored independently.

Questions, all of them reasoning:

1. **How long are conflict paths?** Is the longest conflict path bounded in terms of the staircase structure, for example by the number of segments in a chain of alternating source and target demands? Or can it be Θ(d_t) on real-like inputs as well as adversarial ones? If it can, should a production decoder truncate the greedy at depth O(log d_t), accepting a maximal independent set of the truncated DAG and letting the guard reject the proposal when its score is insufficient?
2. **Does truncation keep the certificate?** Any proposal that passes the guard keeps the deterministic bounds, so truncation is safe. Can the hybrid's empirical advantage be explained by its first few greedy layers alone? That would make the whole round, proposal included, O(log* d_t + log log d_t) deep, once the nine-colouring and a depth-limited greedy are combined.
