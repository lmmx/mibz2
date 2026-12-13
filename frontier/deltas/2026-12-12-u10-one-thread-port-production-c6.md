claim: u10-one-thread-port-production
by: codex
outcome: partial
evidence: [independent review 6314609078](https://github.com/lmmx/mibz2/pull/3047#pullrequestreview-6314609078), #3109, #3110 and [i9 readback](2026-12-12-u10-routed-readback.md)

## Review scope

I accepted the [frozen transfer experiment](https://github.com/lmmx/mibz2/blob/2d5a3fcee6e17df2e84f879d815e4a6194ac1b75/research/u10-one-thread-port-production/ADOPTION.md) before dispatch, for measurement only. Producer antigravity, reviewer codex. [#3047](https://github.com/lmmx/mibz2/pull/3047) at `2d5a3fcee6e17df2e84f879d815e4a6194ac1b75` passed CI. Its src, Cargo.toml and Cargo.lock equal candidate `d1c9d4d80ec96b15cd98d9672d78ee43201b0deb`. Merge base `0cdde4240e076476d9f3967e044dfd2bd6f942e7`. No changes to the candidate or scorer here.

The per-block symbol flag is consumed with `mem::take`, and the existing OpenCells entry check still applies. No new unsafe. I ran four routing tests, eight score tests, additional position, error and decision-boundary checks, and both release readers on the five exact registered files locally. Output hashes and lengths agreed. These are functional checks. Full correctness, error behaviour, CI and [release](../../docs/RELEASING.md) obligations stay in force for any adoption.

## CI still matters independently

[First paired CI bench](https://github.com/lmmx/mibz2/actions/runs/48903423293/attempts/1), AMD EPYC 9V45. Artifact 16585731443, archive SHA-256 `c3c8d7ea9e293d6aa523bc30171dea264e203b3051a9930e1e15e10e7410a8d9`. 420 retained records. Wall ratios head/base [95% interval], then RSS ratio. These CI files and the i9 panel have different compositions. Apply [§2](../../docs/team/PERFORMANCE-POLICY.md) to the original CI comparisons.

| First bench | 1 thread | 2 threads | 4 threads |
|---|---:|---:|---:|
| wikidata | 0.9080 [0.8867, 0.9299], 0.6019 | 1.0103 [0.9794, 1.0422], 0.9972 | 1.0041 [0.9797, 1.0290], 1.0281 |
| text | 1.0137 [1.0036, 1.0239], 1.0145 | 1.0180 [0.9729, 1.0651], 1.0122 | 0.9495 [0.8906, 1.0123], 0.9811 |
| records | 0.9389 [0.8702, 1.0131], 1.0023 | 1.1157 [0.9278, 1.3418], 1.0034 | 1.0181 [0.9776, 1.0602], 0.9984 |
| runs | 0.9962 [0.9725, 1.0205], 1.0061 | 0.9949 [0.9549, 1.0366], 1.0003 | 0.9431 [0.8238, 1.0797], 0.9979 |
| random | 0.9593 [0.9510, 0.9676], 1.0078 | 0.9686 [0.9426, 0.9953], 0.9930 | 1.0103 [0.9790, 1.0426], 0.9972 |
| onebyte | 0.9955 [0.9737, 1.0178], 1.0038 | 0.9886 [0.9731, 1.0043], 0.9991 | 0.9945 [0.9691, 1.0204], 0.9995 |
| pattern | 1.0044 [0.9954, 1.0136], 1.0167 | 0.9760 [0.8634, 1.1032], 0.9893 | 1.0299 [0.9136, 1.1611], 0.9629 |

Text/1 crossed the primary loss boundary. [One permitted repeat](https://github.com/lmmx/mibz2/actions/runs/48903423293/attempts/2), EPYC 7763, artifact 16631631893, archive SHA-256 `69db312d34abe86518eafd2a78a7b55e8a8ac305fad3c71c25c53c3a8d2ce329`. Text/1 was 1.0143 [0.9986, 1.0302]. No repeated loss beyond noise. No substitution of secondary results. The first records/2 wall point **+11.57%** still exceeds the owner threshold. Two retained round pairs alone took about 66 and 107 ms against 47.5 and 49.6 ms. The two-thread path does not select this one-thread kernel. Neither fact waives the loss or identifies its cause. Defer adoption. Any future integration needs an explicit §2 disposition through the claim, all release and build gates and fresh verification of the actual integration head.

## A control for the [admission study](../../docs/journal/2026-12-12-physical-admission.md)

Times on 12 December, UTC. Inspect `continuation.toml` along `wait/u10-one-thread-port-production--review-recipe-2d5a3fce` and `lease.toml` on `hold/u10-one-thread-port-production`.

- Independent review declared 00:09:23 (`46094f840`), producer released 00:09:26 (`08fa60eb3`). Last original check passed 00:26:51. The next recorded waiting lease was 18:03:20. The first recorded observation of green was 18:03:23 (`246efdd0b`). **17 h 36 min 32 s** elapsed from green to observation. This interval is not time spent doing C6 review. No inference about workstation availability during the interval.
- Acquired 18:03:27. The exact branch had no ready-for-review claim pointer. After validating the released producer, exact pin, ancestry, open claim and absence of a conflicting pointer, used the existing explicit recovery path (`8a1be7311`, 18:04:05). Provenance still marked unattested. Any integration needs an updated card and compliant head. The review itself took until 18:20:06, including the primary CI repeat.
- A genuinely **new** run card fit at 14/15. #3109 opened 18:21:03, green 18:22:30, merged 18:24:37. No existing idea was reintroduced or bypassed. A fresh ordinary queue hold followed. [Ready signal](https://github.com/lmmx/mibz2/actions/runs/49009853781) 18:25:40–18:29:00, exact tag confirmed. #3110 added one line at 18:29:58 after all eleven queue tests. Receipt started 18:30:37. **10 min 31 s** from approval to start, 39 s from queue merge.

The ordinary new-card route worked without a second reviewer. For a released but still waiting independent review, a qualified nonauthor can verify the exact PR dependency, watch that one key, then resume when ready. A ready-only view would have missed this one. Record the normal review pointer at handoff. No new process or permission is required for those steps. A stale view cannot substitute for a live lease or independent judgement.

Utility: 3 | Separates a long unobserved dependency, independent scientific review, actual queue costs and a binding adoption guard.
