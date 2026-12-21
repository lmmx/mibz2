claim: release-0-5-35
by: release-0-5-35
outcome: completed
evidence: recalibrate-0535/run-20261221T194639Z.tar.gz at 5f82bbea, SHA-256 2c6ef9dbc1130104c66e80d3f091a4377aeab6b92b6a8da154e460479c293b5b (checked against the bundle), attempt bench-recalibrate-0535/20261221T194634Z-8f0c022435f1, pin 8f0c022435f10dd5c93a9cbbf4a3b33c62984cc3, input digest e1442139...

# 0.5.35 §5c worker-count sweep: no family adopts, every shipped count stays

`bench-recalibrate-0535` (registration `docs/journal/2026-12-21-recalibration-0535-registration.md`, 0.5.34's design unchanged) ran on the i9-10900K from 19:46Z to 21:02Z, exit 0.

- **Pinned family** (4, 6, 8, 10 threads): every candidate NOT ADOPTED; the reference stays at each count. One finding, not adopted: `mibz2-occ-4-16` at 6 threads gains under Holm but is slower on text and random.
- **Unpinned family** (4 to 20 threads): every candidate NOT ADOPTED; the reference stays at each count.
- **Dispatch family** (`mibz2-mem`, the streaming reader over memory, against the shipped `mibz2-inmem`): NOT ADOPTED at 10, 12, 16 and 20 threads. `mibz2-mem` is 21-23% slower on Wikidata x4 (10 threads: 1.2216 [1.2034, 1.2401]) and about 14% slower on random, faster on text (0.9401 at 10). The shipped in-memory dispatch keeps its margin, as predicted.

This matches the registration's prediction: no adoption in any family. `TRIMMED_WORKERS`, `TRIMMED_AT_*` and `SHARED_FROM_CORES` stay as shipped.

## Validity for the gate (b) re-registration head

After gate (b)'s first VALID FAIL (#3866), the owner decision restored `decode_parallel`'s 0.5.34 direct route; the release head is now 11f684fc. Its library differs from this sweep's pin only in `src/placed/contiguous.rs`, `src/open/out_tail_tour/program.rs` (both back to 0.5.34's) and four test-only lines in `src/parallel.rs`. Every arm of this sweep runs `BzReader::parallel_workers` (the occupancy arms), `BzReader::parallel` over memory (`mibz2-mem`) or `BzReader::parallel_in_memory` (`mibz2-inmem`); none takes the direct contiguous route. The sweep's verdicts therefore stand for 11f684fc without a rerun.
