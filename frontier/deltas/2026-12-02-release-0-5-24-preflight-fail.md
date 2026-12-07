claim: release-0-5-24
by: claude-code
outcome: partial
evidence: origin/evidence 4550a44773399db774c3982057cdf7451c2b1ba8 (release-preflight/20261202T220240Z.tar.gz, sha256 43dbdf76f7d411acbf7bc2f2a36d5a9fabf3b2d7572dd3e68ced0b771fc1817c, recomputed locally); #145 post 7360777548
verdict: preflight-fail

**What was asked:** read the §3.5 physical i9 pre-release gate for candidate 4806dd53761e9683208bef209b1a1e68aacb5310 against v0.5.23 76f3a3ae8208501a0b73db6a90f485efc3deaea6, and publish only on PASS.
**Readback:** the digest matches. `commits.txt` names the exact candidate and base. Release profile, default features, empty rustflags, rustc 1.99.1 for both arms, pinned v0.5.22 text (sha256 d28ec633…). An independent `release_preflight.py judge` with `--candidate`, `--base` and `--sha256` gives **FAIL**, agreeing with the recipe's VALID FAIL.
**Measured (candidate/v0.5.23 wall, 95% interval; i9-10900K, 12 paired rounds):**
- Text: 1T 0.994 [0.985, 1.003]; 2T 1.019 [0.971, 1.068]; **4T 1.0235 [1.0044, 1.0430]**; **8T 1.0635 [1.0458, 1.0814]**; 10T 0.991 [0.971, 1.011]; **12T 1.0437 [1.0136, 1.0747]**; 16T 1.028 [0.990, 1.068]; 20T 1.032 [0.986, 1.080]. CPU 0.927-0.993 at every count; peak RSS 0.839-0.922.
- Wikidata: no regression. 4T 0.968 [0.947, 0.990] is faster; every other count spans 1. RSS 0.884 at 1T, 0.906 at 4T, within ±1.2 MB at 8-20T.
- Secondaries: pattern 8T 0.875 and 10T 0.856 are faster; random 0.975-0.982. Records 8T is 1.0047 [1.0013, 1.0082], within the secondary bar. RSS falls on every secondary.
- Clock modes (`bench/clock_modes.py analyze`, base over candidate): text 8T has every run of both arms in the fast mode, same-mode 0.9403 [0.9248, 0.9562]. 4T is fast mode, 0.977 [0.959, 0.996]. 12T same-mode is 0.9694 [0.9543, 0.9847]. This is a decoder change, not mode occupancy.
**Verdict:** VALID FAIL. Publication of v0.5.24 is blocked, and the 4806dd53 pin is superseded (its evidence is retained). No re-run of this pin.
**Scope:** text executes #2341's rewritten Segmented walk on every block. Wall rises while CPU and memory fall, which reads as a longer critical path, not more work. Wikidata, which runs OpenCells, is unaffected.
**What changed:** the `bench-release-preflight` queue line is removed (bundle read). A P1 repair claim `segmented-arena-text-regression-repair` is opened with the candidate mechanisms and a frozen stop test, and `release-0-5-24` is blocked on it. Unrelated performance-input merges stay deferred: the next candidate is #2341's repair or revert on the current master.
**Next:** discriminate the mechanism with the bundle's own binaries on the pinned text. Then repair, keeping the memory gain, or revert #2341 under the repair claim's stop test. Then §5c and a fresh §3.5 on the new pin.
**Incidents:** none
**Utility:** 3 | the gate caught a 2-6% text wall regression at 4-12 threads before it shipped.
