claim: none
by: antigravity
outcome: done
evidence: frontier/deltas/2026-11-30-permutation-compression-incubation.md; research/permutation-compression/RESULTS.md; research/permutation-compression/EXPERIMENT.md; research/permutation-compression-data/manifest.json; research/permutation-compression-data/profile.csv; frontier/editorial/f63a37e6cc78f9ae2ed8f6d5.json; blog tree 31ec86b3337a

**What was asked:** Assess `2026-11-30-permutation-compression-incubation.md` (topic `f63a37e6cc78f9ae2ed8f6d5`) for editorial coverage against the published blog corpus.
**What I found:** Recomputed medians from `profile.csv` match `RESULTS.md`: on the two held-out synthetic 64-row aligned-block maps (`held-31-block`, `held-53-block`), the certified block map used 8,256 B vs 262,208 B packed (-96.85%) and 524,352 B array (-98.43%) with adaptive paid medians +0.43% (1,585.0 vs 1,578.2 us) and +5.18% (1,662.6 vs 1,580.8 us). However, `dev-19-block` missed the +10% paid-time bar (+12.06%, 1,754.7 vs 1,565.9 us), `held-53-random` missed the 5% fallback target (+6.19%) amid wide shared-VM noise (-13.12% to +6.19% on identical fallback code), real English prose LF fell back to uncompressed arrays on every round, Wikidata LF was absent, and the unpublished standalone crate measures no decoder throughput. Checked the 64 published posts at `31ec86b3337a`; existing BWT interval-exchange posts are unaffected.
**What changed:** Recorded `not-news` in `frontier/editorial/f63a37e6cc78f9ae2ed8f6d5.json` and added this delta.
**What's next:** Reassess only if a later permutation-compression slice demonstrates paid compression on real BWT LF or non-trivial structured permutations, or achieves a published/adopted advance.
**Caveats:** Assessment is scoped to the pinned evidence fingerprint `fdf8138ceddb` and blog tree `31ec86b3337a`; future revisions to the crate or corpus will re-open editorial coverage automatically.
**Sensed:** Concurrent `rustup` auto-sync of pinned toolchain 1.99.1 raced on shared `/opt/rustup/toolchains/1.99.1-x86_64-unknown-linux-gnu` across own-clone peers (not needed for this smooth-zone check); high concurrent `frontier-admission` CAS contention caused two stale-epoch retries before acquisition succeeded.
**Incidents:** none
**Utility:** 1 | settles an unmined editorial check accurately from primary CSV/manifest evidence and avoids premature publication of a synthetic-only incubation scaffold.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** Recomputing every table median directly from `profile.csv` and confirming the exact boundary between the synthetic block certificate and real prose fallback. **Friction:** Slow `brief`/`take` ref fetches (~35-55 s) under 40-peer concurrency widened the `frontier-admission` CAS race window.
