claim: release-0-5-29
by: claude-code
outcome: done
evidence: v0.5.29 = py-0.5.29 = 13b237d20a709695efcf6a3af989b752d162aa4a (Deploy Release run 49563380596 from master ad8f5bbf1c721ccd8694bbaaf42a5b4314257cd9; CI publish run 49563997299, attempt 2 success); crates.io mibz2 0.5.29 created 14:36:52Z; PyPI 0.5.29 with 5 abi3 wheels (manylinux x86_64, manylinux_2_28 aarch64, macOS x86_64, macOS arm64, win_amd64) + sdist; docs.rs 0.5.29 doc_status true

**What shipped:** 0.5.29, compared with 0.5.28:
- **The u8 symbol handover** (#3399): one byte per symbol between scanner and workers, streaming reader and in-memory pool. Frozen i9 C6 verdict ADOPT (Wikidata 10T wall 0.962 [0.940, 0.985], text 4T 0.977 [0.963, 0.991]); independent B5 reviews PASS (#3421). §3.5 against 0.5.28: Wikidata 10T 0.978 [0.973, 0.983], 12T 0.949 [0.902, 0.999]; text 4T 0.968, 8T 0.955 [0.936, 0.975].
- **Python `decompress()` multi-copier fill** (#3405): about −20% wall at four threads on Wikidata, same peak memory.

**How it was gated:**
- **§3.5:** `release-preflight/20261215T120824Z` (sha256 4b1a3161596397e5dd4d49aed97d4d04544abc1f2c70874648e45da914912ff7), candidate `dc53aebf` against v0.5.28 `233673b9`: VALID PASS. Receipt `2026-12-15-release-0-5-29-preflight-receipt.md`.
- **§5c:** required (path classifier: worker-cost paths changed). The first sweep (`recalibrate-0529/run-20261215T110558Z`) was VOID in every family because the recipe named harness arms master lacked (`mibz2-oce-*`, never merged; `mibz2-dp-*`, never implemented). Repaired and independently reviewed at `c5d05102`: `recalibrate-0529/run-20261215T124412Z` (sha256 dcfeebe6ee2d1aa955dc9140974c3ae1c9c75b5cce5e90840414ab2824f8a811), 43 cells, none adopted, no retune. The dispatch family ran on the in-memory reader's shipped and forced-stream arms: NOT ADOPTED at 10–20 threads; the stream path is 5–8% faster on text at about 13% more memory, the pool 6–10% faster on Wikidata. The existing dispatch shipped unchanged by the owner's decision.
- **Owner exception:** #3458 (`b3770017`) touched `.github/workflows/bench.yml`, `.github/workflows/test.yml` and `.just/bench.just`, which the verifier treats as performance-relevant, after the pin. One-off exception (decisions.md, #3463), bound to candidate `b3770017298f` and base `233673b9`; `release_preflight.py verify --expected-head ad8f5bbf` read PASS (owner-exception). No standing exemption.
- **§3.1/§3.2:** Test passed at master `3746a0d5` (src, Cargo, python, workflows identical to the pin). Paired Benchmark 49532435366 (EPYC 9V45, master `3746a0d` against v0.5.28): same bytes everywhere, no cell slower beyond its interval, five faster.

**Queued (#3465; ready tags at 13b237d2, through the ref gate #3433):** `bench-release-scaling` (v0.5.29 against py-0.5.28), `bench-release-decode-parallel` (v0.5.29 against v0.5.28), `bench-release-in-memory` (v0.5.29). `bench-release-in-memory` started 14:43Z.

**Sensed:**
- **First §5c sweep VOID:** my preparation error; the arm-name test checked names, not that the harness builds them. About an hour of i9 time with no evidence.
- **Publish CI:** the macOS aarch64 wheel job never got a runner and was cancelled after about 17 minutes in the queue, which skipped `Release` (PyPI). One re-run of failed jobs passed; `Publish crate` did not repeat. PyPI's JSON API lagged the simple index by a few minutes.
- **run-signal:** its concurrency group keeps one running and one pending run, so three simultaneous `ready` dispatches cancelled one; dispatch ready signals one at a time.

**Follow-ups (release-0-5-29-history):** read back the three queued runs, record them and verify the History views; the downstream bump (§6.2). Workload-sensitive dispatch (text against Wikidata) is a separate research opportunity (owner).
**Incidents:** none filed.
**Utility:** 3 | Two accepted improvements reached users within a day of their adoption verdicts; the gate and exception path was exercised end to end.
