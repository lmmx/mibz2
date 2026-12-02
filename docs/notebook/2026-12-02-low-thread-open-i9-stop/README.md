# Low-thread OpenCells: verified i9 STOP, retained worker-only rescue

## Exact evidence and replay

- Candidate: `d73352924abc07102f7e9c8e1198f26f991570d7` (PR #1940), control `cc2dfab6bcea4dea8fcfea4856980b979f5ba907`; default features, Rust 1.99.1, physical i9-10900K, 10 cores / 20 allowed CPUs, unlimited quota.
- Evidence commit: `f8b82d0cf4b9006235152607311da1e890318b3a`, archive `low-thread-open-i9/run-20261201T191440Z.tar.gz`.
- Archive SHA-256 independently matched its sidecar: `8a46da21a8c025643ac1ec1123e02f995a6285a9c5b43a30c6e1cbf421eca8cf`.
- Archived registration matches the candidate blob byte-for-byte: SHA-256 `9c26cd8491578283bfc915bb095dda0622f0377ff27db49261468ff2bc352442`.
- Replayed the frozen `bench/low_thread_open_i9.py score` in a separate extracted copy. `summary.json` reproduced byte-for-byte. Its 19 recipe unit tests passed. Independent standard-library recomputation of all 21 geometric paired wall ratios and median paired RSS ratios matched at relative tolerance `1e-12`.
- All 504 timed rows and 42 untimed libbzip2 SHA-256 parity records passed the scorer. Both source-built binaries are distinct; both four-lane walk disassemblies have 490 instructions. Source, features, quota, identity and smoke guards pass. The archived shallow checkout records `ancestry_checked = null`; full-history readback independently confirms the control is an ancestor of the candidate and the exact registered four-file source diff.
- Readback master `bf327a2e5ddcf9b0c686f7026f36178997a7f0af` has zero production-input diff against the control (`src`, `Cargo.toml`, `Cargo.lock`, `build.rs`, `python`, `pyproject.toml`). These results are current evidence for this candidate, not a new candidate qualification.

To replay, fetch PR #1940 and the evidence commit, extract the archive safely into a fresh directory, and run the frozen scorer from the candidate on a copy of that directory. The raw archive is authoritative; the adjacent summary is a readable copy, not replacement evidence.

## Frozen verdict: STOP

Rule 2 fails on `text/1`: wall ratio **1.0240 [1.0124, 1.0358]**. Rules 1, 3, 4 and 5 pass. No secondary cell triggers the registration's same-binary layout-check exception. No threshold, workload or previous verdict changes.

| Corpus / threads | Base median ms | Candidate median ms | Paired wall ratio [95% CI] | Paired RSS ratio | Base / candidate KiB |
|---|---:|---:|---|---:|---:|
| wikidata / 1 | 1352.850 | 1279.600 | 0.9383 [0.9267, 0.9501] | 0.6177 | 29608 / 18240 |
| wikidata / 2 | 643.000 | 570.050 | 0.8835 [0.8653, 0.9022] | 0.6245 | 65716 / 40800 |
| wikidata / 3 | 462.450 | 390.350 | 0.8484 [0.8306, 0.8665] | 0.4937 | 90706 / 44800 |
| text / 1 | 44.500 | 45.600 | 1.0240 [1.0124, 1.0358] | 1.0000 | 18080 / 18080 |
| text / 2 | 27.300 | 28.150 | 1.0228 [0.9910, 1.0556] | 1.0000 | 32558 / 32080 |
| text / 3 | 22.450 | 23.050 | 1.0214 [0.9991, 1.0443] | 0.9823 | 44378 / 43492 |
| random / 1 | 86.700 | 86.550 | 0.9941 [0.9767, 1.0118] | 1.0000 | 23200 / 23360 |
| random / 2 | 44.150 | 43.950 | 1.0002 [0.9895, 1.0110] | 1.0000 | 40160 / 40160 |
| random / 3 | 34.400 | 34.500 | 1.0029 [0.9935, 1.0123] | 1.0000 | 45120 / 44960 |
| records / 1 | 100.600 | 100.000 | 0.9943 [0.9816, 1.0072] | 1.0000 | 23360 / 23520 |
| records / 2 | 48.800 | 48.250 | 0.9972 [0.9868, 1.0078] | 1.0000 | 43272 / 43272 |
| records / 3 | 38.100 | 38.150 | 1.0022 [0.9942, 1.0102] | 1.0000 | 47596 / 47596 |
| runs / 1 | 6.600 | 6.700 | 1.0187 [0.9945, 1.0436] | 1.0000 | 19360 / 19360 |
| runs / 2 | 9.250 | 9.300 | 1.0064 [0.9929, 1.0200] | 1.0000 | 20160 / 20160 |
| runs / 3 | 9.500 | 9.400 | 0.9929 [0.9744, 1.0118] | 1.0000 | 20160 / 20160 |
| pattern / 1 | 21.500 | 21.700 | 1.0171 [0.9646, 1.0724] | 1.0000 | 12320 / 12320 |
| pattern / 2 | 14.800 | 14.750 | 0.9930 [0.9747, 1.0116] | 0.9923 | 20640 / 20560 |
| pattern / 3 | 13.500 | 13.250 | 0.9893 [0.9482, 1.0322] | 0.9972 | 28480 / 28400 |
| onebyte / 1 | 10.650 | 10.450 | 0.9966 [0.9653, 1.0290] | 1.0000 | 29920 / 29920 |
| onebyte / 2 | 13.450 | 13.400 | 0.9932 [0.9795, 1.0071] | 1.0000 | 29920 / 29920 |
| onebyte / 3 | 13.450 | 13.650 | 1.0124 [0.9922, 1.0331] | 0.9973 | 29920 / 29920 |

Ratios are paired statistics, not ratios of displayed marginal medians. Every secondary point above 1.000 remains listed in `summary.json`: random/2, random/3, records/3, runs/1, runs/2, pattern/1 and onebyte/3. The maximum is runs/1 at 1.0187. No non-Wikidata RSS cell exceeds 1.020.

## Trade-off and smallest distinct rescue

Wikidata gains are substantial: wall improves 6.17%, 11.65% and 15.16% at 1/2/3 threads, with paired peak-RSS reductions of 38.23%, 37.55% and 50.63%. The text/1 median cost is about 1.1 ms on a 44.5 ms control. Text/2 and text/3 also have positive wall points (2.28% and 2.14%); their intervals overlap unity, so the frozen test does not call them losses. This is not grounds to declare the text path neutral.

The primary regression is also present in the exact-head CI paired bench: text/1 +2.7% [1.5%, 3.9%], from 60 to 62 ms on AMD EPYC 7763. That different-machine corroboration is not a second physical-i9 run. No unchanged retry is warranted merely to seek PASS, and the registration only expressly permits a same-binary follow-up for 5–10% secondary losses, which did not occur. The standing primary no-loss rule remains binding; this readback does not seek a waiver.

Retrospective counter diagnostic, not a new gate: geometric candidate/control retired-instruction ratios are text/1 **1.04826**, text/2 **1.04224**, text/3 **1.03894**, versus Wikidata **0.90694**, **0.90842**, **0.90655**. Text/1 CPU ratio is 1.02306 and cycles ratio 1.02192. These process-wide counters support an actual extra-work hypothesis; they do not locate the overhead or prove code layout irrelevant.

Code inspection identifies a clean first intervention: `examples/ab.rs:1202` chooses sequential `BzReader::new` for `mibz2` at one thread, whereas 2/3 threads choose `BzReader::parallel`. The candidate changes both `Seq`/`decode`/`decode_blocks` and worker routing at once. A **worker-only rescue** can keep all sequential APIs on Cells and change only low-thread parallel dispatch. Preserve one-worker plans too initially; retain existing higher-thread/pinned trims instead of broadening the experiment. This removes the tested sequential-route change without trying to identify a corpus. It deliberately forgoes the 1T Wikidata gain and does not prove the new binary will meet the text guard.

Continue under the existing `low-thread-open-unification` claim with this narrower mechanism: (1) freeze a bounded comparison before new data, separating sequential from parallel routes; (2) use a source-built worker-only candidate, current master control, and the original full-route candidate as a diagnostic, preserving all seven corpora; (3) verify unchanged sequential dispatch and malformed-input/byte parity, then test whether useful 2/3-thread Wikidata gains survive with no primary loss and no new memory loss; (4) only a promising diagnostic warrants a fresh independently reviewed C6 adoption registration and target-machine queue entry. Do not reuse the failed registration as authority or remove 1T from its record. If the shared text overhead remains, diagnose admission/fallback work before considering any per-block property selector.

The frozen all-low-thread candidate is rejected for adoption and PR #1940 may close unmerged with its branch retained. The claim stays open only for the distinct bounded rescue. Reading and disposing this returned run is complete; no production code, new benchmark, or new workstation spending is part of this readback.

## Queue completion limitation

Queue-only PR #2262 removes the completed queue row. The documented `run-signal.yml signal=retire` operation is absent from the actual master workflow (only ready/hold/clear/reconcile are accepted); `clear` deletes both tags without the required pin and hold checks. No substitute deletion was attempted. Incident `2026-12-02T121700Z-e35fee.md` on `swarm/incidents` records this exact blocker. After queue removal the preserved bare `ready/bench-low-thread-open-i9` tag is not runnable supply. Completing its safe retirement requires the documented exact-pin operation; the evidence readback and original-candidate rejection do not depend on it.
