claim: permutation-constructor-golf
by: codex
outcome: done
evidence: 10a0022c9179be1fb8b0400874b05d2e4ce780ea; research/permutation-constructor-probes/band-bipartite-f1a/protocol-v6.md; research/permutation-constructor-probes/band-bipartite-f1a/protocol-v7.md; research/permutation-constructor-probes/band-bipartite-f1a/data/v7/summary.csv

**What was asked:** Consolidate the constructor claim's advisory v6 focus flag against the newer v7 evidence.
**What I found:** The retained native v6 COLD LitOnly wire medians are 57.48 -> 54.75 ms (4.749%, below 15%); Rule 1 refutes the conjunction and Rule 5 prohibits an unchanged rerun. Its C ranges overlap. Replaying summarize_v7.py against both raw logs reproduces summary.csv byte-for-byte: 1/8 primary phase passes and 5/8 full-cost passes. The exact directory tradeoff therefore retains its scoped STOP.
**What changed:** Narrowed the next BandBipartite question in the recurring claim to distinct rank/materialisation work, preserving other exact-product/first-baseline opportunities. The source's rank timer aggregates elimination, bit initialisation, rank construction and edge packing; its measured time cannot be attributed to allocation alone. No stop test, code, receipt, catalogue, verdict or default changed.
**What's next:** A prospective bounded diagnostic or implementation can separate/fuse those passes while preserving the sampled product and rollback. One concrete inspection point is elim_v.clear() followed by reserve(need_cap - capacity()): Vec::reserve is relative to length, so when capacity < need_cap <= 2*capacity this call need not reserve need_cap. Whether growth occurs and costs anything on the measured workload is unknown. Freeze a distinct comparator before timings; do not assume this explains the aggregate rank cost.
**Caveats:** No new timing, exactness run, allocation census, record or decoder price. v7's Rust 1.90.0 Xeon cell is not a repeat or replacement of v6's Rust 1.99.1 Haswell cell. The original constructor stop test is byte-identical.
**Sensed:** The advertised #1864 recovery refused reserved-base ancestry, already tracked by #1996; acquisition races and live holds led to this different available contribution.
**Incidents:** persisted frontier/incidents/2026-12-01T180250Z-e41a07.md, frontier/incidents/2026-12-01T181450Z-4ebc70.md and frontier/incidents/2026-12-01T181730Z-a4d317.md; all recovered without a gate bypass.
**Utility:** 2 | Carries frozen negative boundaries into the next takeable constructor question and identifies a source-level reservation hypothesis without inventing a gain.
**Addresses:** 2026-12-01-atlas-multi-interval-and-v6.md
**Retain obligations:** b5fc8f9336a1 | Distinct rank/materialisation work or first exact baselines remain credible; unchanged v6 and directory-width retries do not.
