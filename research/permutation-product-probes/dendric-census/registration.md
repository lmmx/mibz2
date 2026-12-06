# Dendric census: registration (frozen before data)

Investigation `permutation-product-discovery--dendric-census`. Lease question recorded on
`hold/permutation-product-discovery--dendric-census` at acquisition. Source: experiment (a) of
[the clocks synthesis reviews](../../../docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis-reviews.md)
§7.6: "If the expensive residual work is concentrated where extension graphs are far from trees,
return-word induction is dead for this data."

**Corpus.** `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452` with `bench/wikidata.py`,
SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. The held-out split
is that of `kgram-flat-frontier`: blocks with `r·64 ≥ n` and `r·100 < 21n` (233 of 431), and the
last 116 of them (104,398,845 B). All four counts are asserted.

**Objects.** Each block is the cyclic text of its BWT. A **maximal repeat** is a factor `m`
(including the empty word) with at least two preceding bytes and at least two following bytes.
Its **extension graph** is bipartite, with an edge from `a` to `b` when `a m b` occurs. We
record:

- `b0`, its number of components;
- `b1 = E − V + b0`, its cycle rank;
- `μ = E − V + 1`, the bispecial multiplicity. `μ = 0` is neutral, and for a tree `μ = 0`.

**Weight.** The weight is current Open edge work. An Open retained row is a row in a maximal
last-column run of at most `LIMIT = 16` rows (`src/open.rs`), or the marked row. Each such row is
one Open visit per decode. Each retained row is attributed to the **deepest** maximal repeat
whose section contains it.

**Decision rule.** Let `W` be the total retained rows.

- *Scoped dead end* for return-word (dendric) induction on this data, if at least 50% of `W`
  attributes to non-tree graphs **and** at least 25% to far-from-tree graphs (`b1 ≥ 2` or
  `b0 ≥ 3`).
- *Positive lead*, if at least 75% of `W` attributes to trees (`b0 = 1`, `b1 = 0`).
- *Inconclusive* otherwise. The distribution is reported in every case.

**Secondary (descriptive, no decision).** These are reported but decide nothing:

- the shares by `(b0, b1)`, by `μ` and by depth bucket;
- the unweighted share of tree maximal repeats;
- the per-block counts.

As a consistency anchor, the retained-row total should be close to the 13.53 M `openL16` visits
reported on the same held-out blocks by `open-selective-contraction`.

**Exactness.** The census probe asserts several things on every held-out block:

- the stable LF of the column is one cycle;
- the text it spells equals `mibz2::bwt::walk`;
- each cyclic LCP is shorter than `n`.

`--selftest` compares the trie traversal and the attribution with brute force over every factor
of 3,000 random small cyclic texts, with thin-run limits 1–4. Any mismatch stops the census.

**Not claimed.** No timing and no decoder change. No credit is removed for short-period repeats
or affine-repeat absorption; that is reported as a caveat. A dendric verdict on this measure
decides nothing about routing cost (Dot's question). It bounds only the vocabulary side.

**Budget.** 3 hours wall in total, on a 2-vCPU container, single run.
