# Equal-block navigation results

On both held-out aligned-block permutations the adaptive representation used
8,256 bytes versus 262,208 packed and 524,352 array bytes, saving at least
96.85%. Paid medians were 0.43% and 5.18% slower than the faster baseline
(array). Both meet the registered space/time regime. Uniform seed 53 missed
the separate 5% fallback target at +6.19%. No decoder throughput was measured.

Seven interleaved rounds per dataset, 65,536 rows, 524,288 independent
lookups per round, shared Intel Xeon Platinum 8573C Linux VM, Rust 1.90.0
release profile. The table gives medians in microseconds. Fixed structural
builds reject all outside-domain inputs. The free-choice oracle picks the
fastest *median paid* eligible fixed arm, including build and validation.
Reported regret is signed. Negative fallback overhead reflects noisy runs of
essentially the same implementation and is not evidence of a speedup.

| Held-out input | Array | Packed | Blocks | Adaptive | Adaptive vs oracle |
|---|---:|---:|---:|---:|---:|
| Blocks 31 | 1578 | 2663 | 1614 | 1585 | +0.43% |
| Blocks 53 | 1581 | 2521 | 1605 | 1663 | +5.18% |
| Defect 31 | 1743 | 2323 | — | 1548 | −11.19% |
| Defect 53 | 1794 | 2620 | — | 1635 | −8.88% |
| Uniform 31 | 1781 | 2520 | — | 1547 | −13.12% |
| Uniform 53 | 1595 | 2468 | — | 1693 | +6.19% |
| English prose LF | 1409 | 2426 | — | 1418 | +0.66% |

On blocks 31/53, the respective adaptive phase medians in microseconds were
135.5/135.3 validation, 0.7/0.7 selection, 19.4/19.2 construction (includes
full certification) and 1439.9/1518.5 prebuilt query. A median of sums can
differ from the sum of medians. Development block seed 19 exceeded +10%
against array. The positive result applies only to the two registered
held-out block cases and this workload.

The raw CSV contains every successful arm/round, its actual chosen family,
checksum, separate times, bytes and constructor scratch. Input, query
schedule and timed representation account separately: input 262,144 bytes;
schedule 4,194,304 bytes; validation bitmap 8,192 bytes, freed before
construction. Constructor scratch beyond the persistent buffers is O(1).
Peak dynamic library storage including the Map object is the larger of
validation scratch and final representation, excluding borrowed input,
caller scratch, stack temporaries and allocator overhead.

To reproduce from the host repository root:

    python3 research/permutation-compression-data/export.py /tmp/perm-data
    cargo run --release --locked --manifest-path research/permutation-compression/Cargo.toml \
      --bin profile -- /tmp/perm-data/*.u32le > /tmp/perm-profile.csv

Prose LF uses suffix order on 65,535 bytes plus a unique sentinel from each
of two distinct project articles. No raw Wikidata dump/window was found in
the local dataset directories. The repository's window manifest alone cannot
supply a permutation. CSV timings are local repeated warm lookups with
untimed file loading and schedule generation. Signed medians do not
establish general selector overhead, cold-cache effects or dependent-walk
latency. Preserve this narrow certificate and its exclusions.

The copied crate passes release tests without the parent checkout. The root
manifest and dependency lockfile are untouched. Root cargo package listing
omits the nested crate and includes the external exporter and evidence under
research/permutation-compression-data. A root packaging exclusion, if desired
for a release, requires a separate reviewed change.
