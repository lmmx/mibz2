# Fewer inverse-BWT visits leave very little time to recover on Read

**Stop at the semantic experiment, 1 January 2027.** On published
[0.5.42](https://github.com/lmmx/mibz2/tree/139e39d32f452fc86df4fcc0b93f2b9b2301da32),
two sweeps of the induced permutation let us replace 26.37 million
dependent visits with 10.82 million packets on Wikidata. That removes
**58.96% of the visits**. It preserves the output work of long dictionary
entries, including about 170 MB of raw spelling. Even giving away all
extra construction, our central model recovers **0.10 / 0.34 ms** on
ordinary 10-thread Read (default / branch-aligned), against a target of
**3.91 / 3.94 ms**. Neither the visit count nor the projection is a
measured speedup.

No paid constructor, release change, pool variant, physical request or
queue entry. The separate compressed-input investigation and C4 are
untouched. A change in producer service or a substantial reduction in
contention could change the conclusion for a different design. This
record establishes neither effect.

[Original criteria](PLAN.md) · [Pre-implementation price](SWEEP.md) ·
[Permutation, storage and exits](CONTRACT.md) · [Measurements and replay](COSTS.md) ·
[Independent review](REVIEW.md) · [Reproduction](REPRODUCE.md) ·
[Frozen decision](VERDICT.md)

## Why this question

The target is `BzReader::parallel(file, 10)` drained with ordinary
`std::io::Read` through EOF and drop. The unmodified release selects its
own worker count. Keep both the CPU bill and the ordered reader's clock.

* [#4219](https://github.com/lmmx/mibz2/blob/ae624fb3ad73ca9dfc66682666c5d11e0cdaad57/research/composition-probes/stream-decode-footprint/README.md)
  eliminated 7,788,330 relocations in one layout but only 0.073–0.223%
  of simulated rank-stage instructions. It left the dependent visits in
  place. All 232 primary rank blocks agree here on size, rank count,
  band count and LONG visits.
* [C4](../../../frontier/deltas/2026-12-31-v0541-c4-readback.md) earned
  0.9746 on fresh whole-output ×4. Its memory savings had been
  overvalued. It supplies no ordinary Read gain to this experiment.
* The two physical streaming losses stand.
  [First](../../../frontier/deltas/2026-12-31-streaming-8gbs-readback.md)
  scored 0.9024 on ×1 but lost on pattern and text EOF.
  [Second](../../../frontier/deltas/2026-12-31-streaming-8gbs-v2-readback.md)
  scored 0.9690 on ×1 and 1.0010 on ×4, with peak RSS ratios 1.212
  and 1.387. Only the stock arms supply wall measurements here.
* The [storage work](../../../docs/journal/2026-12-29-storage-effects/README.md)
  distinguishes the last normal use of an edge from the last possible
  observer on a retry. It also distinguishes a short spelling's true
  length from the 16-byte write. Those constraints rule out overwriting
  arbitrary live links and spilling into unread codes.

## The experiment

Earlier [residual-visit contraction](../residual-visit-contraction/RESULTS.md)
priced candidate subsets and paid for compact remapping or pre-wire
one-hop shortcuts. Here the subset follows from direction changes of
the **induced** permutation. Unbounded paths can cross many bands.
The bounded form pays for opaque commands by limiting the literal
payload. [The design record](SWEEP.md) also compares raw LMS cuts,
halving, literal layers and interval pairs.

After induction, each band maps consecutive sources to strictly increasing
targets. The difference between target and source never decreases within
that band. Two binary searches find the down, fixed and up ranges.
Process down edges in ascending order and up edges in descending order.
Stop at local minima, fixed points and the 96 protected anchors. Everywhere
else, prepend the current command to its resolved successor, which has
exactly one incoming observer. If the 64-bit packet would overflow, keep
the successor as a root. This works across bands and across direction
changes. It needs no estimate of adjacency or literal frequency.

The [executable oracle](sweep.rs) pays for a copy of the graph, checks
every old command against a disjoint partition, walks the actual packets,
spells the marked lap, then uses the release RLE1 and CRC logic. It keeps
the original links for fallback. The [storage analysis](CONTRACT.md)
shows why replacing four-byte entries with eight-byte stores in place
would destroy unread links. Its legal alternatives have further costs.

| Ordinary Read | Blocks / rank graphs | Original visits | Stops with unlimited payload | Extra stops at 64 bits | Packet visits | Removed |
|---|---:|---:|---:|---:|---:|---:|
| Wikidata ×1 | 431 / 232 | 26,368,392 | 8,599,345 | 2,223,376 | 10,822,721 | 58.96% |
| h06 | 142 / 136 | 27,896,313 | 9,143,505 | 2,834,844 | 11,978,349 | 57.06% |
| ×4 | 1,724 / 928 | 105,473,568 | 34,397,380 | 8,893,504 | 43,290,884 | 58.96% |

[Both layouts](data/counts.tsv) agree block by block. [Decoded SHA-256](data/distinct.tsv)
confirms all 142 h06 blocks are distinct from each other and disjoint
from all 431 primary blocks. ×4 is four repeats. The six other corpora
take no packet path. They remain full byte and routing guards.

## Why no kernel earned a timing trial

The [frozen screen](PLAN.md) required an opportunity for 10% less wall
or 20% less worker service with a credible route to elapsed time.
Apply the release price to ×1 only. The sampled physical decoder threads
cost 176.25 core ms per copy. At the specified 0.8359 composition factor
the service hurdle costs 42.170 core ms gross. Chase and spelling cost
34.153 and 33.401. Holding 1,699,182 LONG visits at 9.395 ns each leaves
51.590 core ms to scale. Allow **all** that work to decrease in proportion
to eliminated visits. Preserve RLE1, CRC and the existing wire charge.
Give the new direction tests, splits, joins, addresses, suffix reads,
larger stores, tag decoding, staging and retry **zero incremental cost**.

| ×1 price sensitivity | Gross core ms saved | Worker share after factor | Budget left for construction |
|---|---:|---:|---:|
| Bounded packet, retain LONG | 30.415 | 14.42% | −11.755 ms |
| Bounded, let even LONG scale | 39.827 | 18.89% | −2.343 ms |
| Unlimited, retain LONG | 34.765 | 16.49% | −7.405 ms |
| Unlimited, let even LONG scale | 45.523 | 21.59% | +3.353 ms |

[Prices](data/price.tsv) are scenarios. The last line requires both an
unbounded entry and unexplained LONG savings and leaves only **0.623
cycles per original rank**. Even the bounded version requires 6,134,134
boundary probes and 15,545,671 joins over 826,786 bands. No plausible
way to pay for them emerged. With LONG fixed it would have to eliminate
81.74% of visits. A five-command entry can eliminate at most 80%, even
on an ideal permutation. Removing the composition discount entirely
gives 17.26% bounded and 19.72% unlimited with LONG fixed.

A perfect removal of just chase, induction, wiring or verification also
falls below the service hurdle. Even the 43.404 ms rank front would
have to lose over 97% of its cost while still recovering the ordered
ranks and strip information. More importantly, at fixed producer service
and fitted residual even **zero** worker time saves only 0.77 / 1.14 ms
on the median trace shapes. [The exposure checks](COSTS.md) explain how
sensitive that estimate is to variability and which blocks actually
held up the reader. These are conditional screens, not a general lower
bound on every possible decoder.

## Disposition

The independent review found no material second design. The frozen
failure was decisive before the 90-minute review point. The subsequent
work checked recovery, distinctness, service accounting and sensitivity
without new timed arms. Both release suites and all 79 public cases
including 54 errors agree. No candidate reached the paired timing,
breadth-performance, RSS or shared i9 gates. There is no physical
speedup claim. Retain this as negative evidence. A future change would
need to explain which additional service disappears and why it advances
the last ordered delivery.
