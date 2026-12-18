claim: whole-output-parallel-placement-production
by: claude-code
outcome: blocked
evidence: origin/evidence:bench-whole-output-placement-i9/20261214T203609Z-1a9770b6e231-batch-0001.tar.gz (final, SHA-256 cf4e0f800e79e2e462def9af50d461a3955cd903d046385204ec56e1db619b11, evidence commit a99cc183; batch-0000 c0af97fd8e55bb729b85e4e273768967e1619cee343a5c348a5ddce272453cda, evidence commit fdd83c39), receipts/bench-whole-output-placement-i9/20261214T203609Z-1a9770b6e231/, pin 1a9770b6e231c0d847b8c159b0616e92f2dc6011 (candidate 50de27e1), registration ac10838a
verdict: OWNER, under the frozen §2c rule (research/composition-probes/whole-output-parallel-placement/README.md, item 2). #3366's parallel copiers against #3294's shipped first-touch assembly, in one `ab` build on the i9 (i9-10900K, `--spread`):

| Wikidata | API ratio [95%] | wins | API ms (ref → cand) | cand GB/s | wall ratio [95%] | CPU ratio |
|---|---|---|---|---|---|---|
| 2T | 0.9936 [0.9770, 1.0104] | 7/16 | 234.4 → 232.7 | 0.90 | 0.9938 | 0.999 |
| 4T | **1.0211 [1.0059, 1.0365]** | 4/16 | 97.0 → 98.9 | 2.12 | 1.0167 [1.0054, 1.0280] | 1.021 |
| 8T | 0.9585 [0.9368, 0.9808] | 13/16 | 62.6 → 59.9 | 3.50 | 0.9717 | 1.012 |
| 10T | 0.9153 [0.8979, 0.9331] | 16/16 | 56.7 → 51.8 | 4.05 | 0.9525 | 1.019 |
| 12T | 0.8619 [0.8447, 0.8794] | 16/16 | 61.4 → 52.5 | 3.99 | 0.9077 | 1.092 |
| 20T | 0.8644 [0.8484, 0.8807] | 16/16 | 61.3 → 53.1 | 3.95 | 0.9089 | 1.077 |

- **Text** (primary): no cell is a loss beyond noise. The API point estimates run from 0.987 to 1.046; the 2T interval is [0.9917, 1.1042].
- **Random** (secondary): every point estimate is at most 1.0. At 4T it is faster beyond noise: 0.9878 [0.9786, 0.9971].
- **Memory:** the VmHWM ratio is within 0.89–1.023 everywhere. The largest growth is +12.5 MiB, Wikidata 12T maximum.
- **The scorer's rule 2 (API):** `owner`. The Wikidata 4T loss is beyond noise, and a Wikidata loss is never delegated (PERFORMANCE-POLICY §2 rule 2).
**Checks:**
- The run ended with exit 0, and both batch bundles' SHA-256 match their receipts.
- I scored with the frozen `score.py` from a checkout at the pin, read-only: `verify_grid` ok, 576 runs.
- The pin passes the recipe's dispatch carry test against candidate `50de27e1`.
- No rerun: a frozen pin is never rerun.
**Reading:**
- The mechanism transfers where it was aimed. From 10 threads up, the copiers take the fresh-output bound off the reader, and `decode_parallel`'s whole-output API reaches about 4 GB/s on Wikidata, up from about 3.5. That is 8.5–13.8% faster at the API boundary and 5–9% in wall time.
- At 4 threads, the 4 copiers this machine gets (`ceil(20/5)`) run beside 4 decode threads. They cost 2% CPU and about 1.9 ms, with no output-bound time left to win back.
- The cost follows from the copier count depending on the machine and not on the decode's `threads`. The PR disclosed that choice, because `src/lib.rs` is reserved by #3047's park.
**Disposition:**
- **Owner-reserved.** #3366 does not merge on this evidence. It stays open at `1a9770b6`, with its B5 review 6339064026 and review 6338978239 (both FIT) and CI green including Miri.
- The precise trade-off and a recommendation are in the claim's `needs_louis`. The recommendation is to accept: `mibz2.decompress` defaults to every available CPU, 20 on the i9, where Wikidata is 13.6% faster at the API.
- **If Louis accepts,** #3366 merges at `1a9770b6`, unchanged, under the exact-head gates, with its Changelog-Performance trailer. 0.5.27 then follows RELEASING §3, including the §3.5 i9 gate.
- **If Louis declines,** the verdict stands and #3366 closes unmerged.
- **Either way,** the 4T cost suggests a distinct bounded rescue once #3047 releases `src/lib.rs`: scale the copiers with the decode threads, for example zero extra copiers below 8 threads. That would be a new investigation, never a rerun of this pin.
- **Release:** nothing is unreleased on master since 0.5.26, so there is no 0.5.27 to cut until #3366 (or another default-path change) merges.
**Queue:** the completed `bench-whole-output-placement-i9` row is removed. Its bare ready tag waits for the guarded batch retire.

Utility: 4 | The first public-API whole-output gain from parallel placement (Wikidata about 4 GB/s at 10–20T on the i9), held only by an owner-reserved 2% Wikidata cost at 4T.
