# Frame demand after #4152

**LAZY_PAGES stands.** Keep the free-list-corrected #3987 port as the qualified fallback. The repair eliminates a real allocation, but these data do not establish recovery of 9 ms without losses. No rerun, new hardware result, queue action, waiver or production change.

## What actually ran on the losing inputs

The original i9 bundle verified against its receipt and the pinned scorer reproduced score.json byte for byte. Its single comparison at 58b4ce5b combined sharing, framing and a different binary. On fresh Wikidata ×4 it measured −9.43 ms, −258 MB reads, −363 MB writes and −5,106 faults. The lazy control measured −2.75 ms. These gains overlap, including with the direct lifecycle work. Do not add them.

In the VM census neither losing input ever asks for a frame. Rank-frame access, queue exchange and tape traffic cannot explain the losses on that path. Both still execute ordinary shelf handling, including a symbol borrow before each read and returns after planning. The eager arm also reserves a slab before it even knows which blocks need one. On records three candidates give three active decoders, with little opportunity for reuse. On onebyte one block gives one active decoder and no inter-worker reuse. Its 180-byte initial estimate grows to 5,000,000 output bytes across two epochs. No output or worker reuse across calls is assumed.

| Evidence | records | onebyte |
|---|---:|---:|
| i9 frames minus base, ms | +0.226 | +0.094 |
| i9 default / jcc32 differences, ms | +0.374 / +0.078 | +0.095 / +0.093 |
| i9 layout interaction, ms with 95% interval | −0.297 [−0.900, +0.307] | −0.002 [−0.158, +0.154] |
| i9 extra minor faults | 3.27 | 0.98 |
| VM eager slab bytes → repaired | 6,336,512 → 0 | 2,113,536 → 0 |
| VM eager calloc plus free, median / mean µs | 18.4 / 148.0 | 36.7 / 111.7 |
| VM deferred / eager, same executable | 0.996 [0.935, 1.062] | 0.954 [0.890, 1.023] |
| VM repair / original frames | 0.987 [0.928, 1.050] | 0.987 [0.916, 1.062] |
| VM repair / private ordinary scratch | 1.030 [0.963, 1.102] | 0.952 [0.882, 1.028] |

The allocator brackets show why the size of a reservation is a poor proxy for paid work. Fresh mappings only fault on touch. The VM's long tails include 2.74 and 1.25 ms maximum combined brackets. In the same binary, deferral saved 0.77 and 0.69 faults on average. A real fixed cost disappears, but neither wall contrast establishes its contribution to the physical loss. Layout changed the VM onebyte frames/base ratio from 0.844 to 1.033, while the two i9 ratios were almost equal. The archived CPU sums changed by −0.053 and +0.103 core-ms, respectively. There is no identified single cause for the historical wall deltas. Attributing the remaining difference to scheduling, sharing or layout would require physical interventions absent from the receipts. A new three-arm qualification could settle acceptance, not decompose the old experiment.

## Mechanism prices

VM only. Each cell below is the paired geometric call time ratio on ×4. The last column is the mean minor fault difference against base. All ×4 time intervals include parity.

| implementation | / base | / frames | / lazy | faults |
|---|---:|---:|---:|---:|
| shared buffers, contiguous queues and tapes | 1.027 | 1.116 | 1.051 | +165 |
| framed queues and tapes, private ordinary scratch | 1.080 | 1.174 | 1.105 | −5,083 |
| original frames | 0.920 | 1 | — | −5,777 |
| lazy | 0.977 | — | 1 | −5,038 |
| deferred combined | 0.917 | 0.996 | 0.938 | −5,743 |

With sharing held on, the framed implementation saved 5,908 faults against contiguous storage (time ratio 0.892 [0.370, 2.150]). With framing held on, ordinary sharing saved 660 against private vectors (0.849 [0.519, 1.390]). The controls differ in their buffer lifetimes and generated code. Only the combined repair keeps the original measured mechanism and removes the guaranteed unused reservation. Keep the other changes as diagnostic patches only. No layout tuning. The matched executable's ×4 deferred/eager ratio was 1.125 [0.734, 1.724], so startup under the first worker's lock remains a risk. No controller data on this VM.

## Complete VM guard screen

| input | frame requests¹ / framed tapes | repair / base [95%] | median peak ratio |
|---|---:|---:|---:|
| ×4 | 928 / 928 | 0.917 [0.640, 1.314] | 0.975 |
| ×1 | 232 / 232 | 0.968 [0.471, 1.988] | 0.924 |
| h06 | 136 / 136 | 0.946 [0.677, 1.323] | 0.919 |
| text | 1 / 0 | 0.912 [0.795, 1.045] | 0.991 |
| random | 0 / 0 | 1.066 [0.947, 1.200] | 1.003 |
| records | 0 / 0 | 1.027 [0.962, 1.097] | 1.004 |
| runs | 0 / 0 | 0.973 [0.836, 1.133] | 1.014 |
| pattern | 0 / 0 | 1.116 [0.985, 1.264] | 1.003 |
| onebyte | 0 / 0 | 0.921 [0.849, 0.99993] | 1.009 |

¹ Requests count blocks reaching the lending callback. Each nonzero file makes exactly one slab allocation. Text illustrates that first request does not guarantee a completed tape.

Three rounds per large cell, 96 each on the two losses, 24 on the other small guards, in both layouts. The adverse means on random, records and pattern exceed 1.015 but the lower bounds do not exceed one. There is no demonstration of equivalence. ×4 means in both layouts were below one but pooled time was unresolved even against base. Absolute VM times are on a different scale (base ×4 median 1,722 ms, post-hash free 73 ms). The original i9 result is the only qualifying evidence. The physical forecast remains the pre-grid −9 ms [−12,−5] with two residual guard risks, not a projection from this VM.

## Verification and handoff

* 144 direct decodes, no fallback, and 18 public repair decodes matched independent libbz2 output byte for byte. All 4,752 fresh VM observations matched the registered length and hash. All 36 damage cases matched the base error including positions in both layouts.
* Native library suite on the unmodified repaired source (library.txt) reported 361 passed, 7 ignored, one failure. The unchanged parallel.rs topology assertion saw five affinity CPUs versus four under quota. The same test alone reproduced that failure and passed with four visible CPUs (topology.txt). No performance or guard run used restricted affinity. The unrelated BWT stress test was paused during the timed grid and resumed to completion.
* A checked overflow on first request forced zero storage. Forced tape refusal and damaged CRC also matched reference behavior. A one-byte first reservation on h06 forced two epochs with actual tape loans pending at the join. The census saw zero active workers after each scope. All nine allocation counts balanced on return. The maximum frame backing allocation is 48,560,128 bytes, separate from the rest of process memory.
* [Method and bounds](METHOD.md), [independent review](review.md), [reproduction](REPLAY.md), [frozen protocol and forecast](FREEZE.md). See i9.csv, vm.csv, vm.jsonl.gz, summary.txt, census.txt, cost.csv, damage.txt and exact.txt for the evidence. The native Rust tests named miri here are ordinary native executions.
* Stop at the research branch. No registration signal. If authorized later, stage only the repaired candidate identified in review.md with qualification.sh, validate and review the final recipe and check source drift before registering one new attempt. Carry every original gate including 1.5% beyond noise, ×1/h06, 1.05 median peak, route, reads, faults, integrity, both layouts and incremental superiority over lazy. Invalid, failed or ambiguous evidence never authorizes another attempt at the same source. Retain the original B5 and adoption debts.
