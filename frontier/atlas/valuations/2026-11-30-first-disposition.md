# First valuation disposition: two receipts verified, no current price available

- **Date:** 2026-11-30. **Claim:** `permutation-atlas-valuation`.
- **Default baseline:** `origin/master` `4447cfa6b40af25eb39ff0640585823289253f5c`; performance-input fingerprint `81f6127ab8526fbd33be9642468d709fe8ac551c5096bc5bd4fc3ed9ae1c5907`.
- **Catalogue change:** none. No price, record or lever is imported. All four targets stay `historical`.
- **Raw reproduction:** `research/permutation-valuation-probes/2026-11-30-band-bipartite-repro/` (environment, exactness, checker output and the full held-out table).

## Receipts inspected

### `a515fb33:frontier/atlas/constructors/2026-11-30-band-bipartite-f1a.md` — verified; unpriced; not an `f1a` record

**Provenance.** The protocol was frozen at `b0ac841f1d` and left unchanged through the merge. The pin is reachable on `origin/research/band-bipartite-f1a` and is absent from master's history. The corpus rebuilt from `origin/bench-data` matches the receipt's SHA-256 (`82f65ace…9915`).

**Independent reproduction.** The run used a different VM: a 4-vCPU Xeon at 2.10 GHz with 2 MiB of L2 per core and a baseline x86-64 build, with the thread pinned to CPU 0 for 7 repeats. Exactness reproduces in full:

| check | result |
|---|---|
| exhaustive orbits | 5,039/5,039, plus 5/5 invalid inputs rejected |
| synthetic cases | 104/104 |
| guards | 192/192 |
| Wikidata, admitted | 1,864/1,864, no one-use words |
| Wikidata, forced | 1,584/1,584 |

The structural counters are deterministic and identical to the receipt: 10.083 M visits, 61,932 intersections per block, 885 and 340 fused codes per block, 416.8 and 434.6 KiB per block. Held-out COLD medians for paid C+E:

| arm | C+E here | ratio to `ctrl_fwd` here | ratio in the receipt |
|---|---:|---:|---:|
| `ctrl_fwd` | 174.04 ms | 1 | 1 |
| `v2_B2_compact` | 438.80 ms | 2.52× | 2.59× |
| `v2_B4_lit_only` | 379.73 ms | 2.18× | 2.38× |

ΔC is +222 to +280 ms here, against +346 to +449 ms in the receipt. The receipt's NO PAID GAIN verdict and its band-intersection root cause replicate on a second machine. The `guard_random` failure also replicates: no block fell back, and there were 18,949 one-use visits.

**Why it is not imported:**

1. **It is a different product.** The `f1a` witness is RePair's `F1a_repair_inl16`, with 4.53 M visits and 270.7 KiB per block. This constructor builds a single-round disjoint-class contraction, with 10.08 M visits and 416.8 KiB per block. Both satisfy the contract envelope: `tau = 2`, words of 16 B or less, and no one-use words on Wikidata. The products and consumer times differ, so it is not a constructor record for the `f1a` witness (atlas README, "Different products … are not interchangeable records"). It could be imported only under a target of its own, which needs a price first.
2. **Guards fail.** The constructor violates the contract's zero one-use condition on `guard_random`. Even with a price, its record would carry `guards = false`.
3. **There is no matched price** (below).
4. **The guard sizes deviate from the protocol, and the receipt does not say so.** Protocol §4 registers `16×900k` runs, `16×900k` text and `8×200k` random. The code ran `8×200k`, `8×40k` and `8×100k`. The guards actually run are therefore smaller than the registered ones. The verdict does not depend on this, because the H1 and H2 losses are on Wikidata, but a future guard claim should run the registered sizes.
5. **The control is not the current default.** `ctrl_fwd` and `ctrl_fwd_4lane` come from `open_core.rs`, an in-harness mirror of Open's stages. Since #992, 14 default-path commits have changed `src/open*`, `src/outq.rs` and `src/bwt.rs`. Among them, #1775 promotes the bounded-slab 4-lane forward walk to the default. In this cell, C0 and E0 are therefore not the current default's.

Disposition: **unpriced, verified**. The receipt stays in place as the best comparable exact online constructor of its own product, with its scoped obstruction.

### `2c681a60:frontier/atlas/products/2026-11-30-labelled-return-bands.md` — verified proposal; pending

The checker at master is identical to the pin `b7cf739228`, which is on `origin/research/labelled-return-bands`. It reproduces 2, 24, 336, 5,760 and 119,040 cases for n = 1..5, with every bound satisfied. The receipt has no corpus census, byte count or consumer timing, so there is nothing to price. Disposition: **pending**. Revisit only after a real-coordinate band census charges singleton words and lookup metadata.

## Price: what is missing (first obligation)

No bounded existing diagnostic gives a current matched C0/E0/E/g for any witness:

- **C0 and E0.** Both existing harnesses, `examples/ideal_permutation_structures.rs` (#992) and the band-bipartite `open_core.rs`, mirror Open's constants as they stood before #1775. Neither times the current default's Open constructor or its 4-lane consumer. Production timings per phase are the ideal-parts construction oracle (`ideal-construction`, the C oracle). Its renewal is `ideal-parts-model-renewal`, now blocked at PR #1743 (an orphaned PR, `orphaned-pr-handoff`).
- **E.** The prebuilt `F1a`, `F1b` and `F4a` consumer times exist only from #992's VM run, against the old controls. A matched E must be timed in the same harness as the current C0 and E0.
- **g.** The historical value of 39.18 ms is 3% of a stale i9 1-worker wall (1306 ms), applied to VM block timings, which is a cross-cell mix. A matched g needs the whole-decode time of the same blocks in the same cell.

**Smallest next acquisition.** Once #1743 lands, one VM harness at a single master pin should time four things on the 116 held-out Wikidata blocks:

1. production Open C0, from the `ideal-construction` record;
2. the production 4-lane consumer E0;
3. a prebuilt-`F4a` consumer E (#992's builder output, fed to the 4-lane walk);
4. the single-thread whole-decode time T of those same blocks, with g = 0.03·T.

That gives one priced cell for `f4a`, the target matching the current 4-lane default. Next trigger: #1743 merged, or a production C0/E0 per-block timer otherwise on master.

## Reader finding (outside this claim's paths)

In a shallow clone (cloud sessions clone at depth 50), `brief` prints `Permutation atlas: UNKNOWN: unverified evidence 943abeb5:…`. The reason is that `git cat-file -e` cannot see the evidence pin. After `git fetch --unshallow`, the reader prints the four historical rows correctly. Every cloud participant has seen the atlas as UNKNOWN. Recorded as idea claim `atlas-reader-shallow-clone`.
