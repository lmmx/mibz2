claim: release-0-5-28
by: claude-code
outcome: done
evidence: v0.5.28 = py-0.5.28 = 233673b9a921fdf589c1304f24b2674f936a2fc5 (Deploy Release run 49506621802 from master 7786b08d154cde102ed942df3b348ed4de45e48a; CI publish run 49507389845 success, every wheel job, sdist, Publish crate and Release); crates.io max_version 0.5.28; PyPI 0.5.28 with 5 abi3 wheels (manylinux x86_64, manylinux_2_28 aarch64, macOS x86_64, macOS arm64, win_amd64) + sdist; docs.rs 0.5.28 doc_status true

**What shipped:** 0.5.28, compared with 0.5.27:
- **The routed one-thread reader** (#3047). `BzReader::new`, `decode` and `decode_blocks` route each one-thread block to OpenCells or Cells by its run-record and symbol share. Wikidata one-thread wall on the i9-10900K: 0.8825 [0.8732, 0.8919] in the frozen C6 screen, 0.7397 and 0.7380 in the two §3.5 release checks; peak RSS 0.591.
- **Python's single-copy whole-output handover** (#3394, B5 #3396). Peak memory on Wikidata −36..−45% for `decompress`, `open(path).read()` and `BZ2Reader.read()`, at the same speed.

**How it was gated:**
- **§3.5:** two frozen VALID FAILs against py-0.5.27 (Wikidata 20T 1.0150 at 2a34e816; Wikidata 12T 1.0590 at bb6d710c), neither replicating in the other run. The owner's exact-pin waiver `release-preflight-waiver: bb6d710c… ea0bbacc…` (#3420). Both verdicts unchanged; no third run, no revert. `release_preflight.py verify --expected-head 7786b08d` read PASS (owner-exception), and the Deploy workflow's own verify passed.
- **Build inputs:** `git diff bb6d710c 233673b9` over `src`, `python`, `examples`, `tests`, `build.rs`, `Cargo.*`, `pyproject.toml` and the toolchain shows only the three version lines. Master's commits since the pin are frontier, research, bench recipes and the journal.
- **§3.1:** at the pin bb6d710c, Test (dispatch 49444281420), Miri (49444284236) and Fingerprint (49442901292) succeeded. At the released head 7786b08d, Test (49504136256) and the site build (49504136320, build job) succeeded; Fingerprint's inputs are identical to bb6d710c's.
- **§3.2:** paired Benchmark 49440453589 (EPYC 7763, master 2a34e816 against v0.5.27). The Rust bench does not build #3394's Python-only change, so it is reused.
- **§5c and §5a:** not required. The release touches `src/open.rs`, `src/read.rs`, `src/lib.rs`, `src/handover.rs`, `src/python.rs` and `python/`. Neither the workers path, the team path, the plan policy nor the window changed.
- **§3.3 feature retention:** `[features]` is unchanged since 0.5.27 (only the version line moved in `Cargo.toml`); its retention notes were not re-reviewed for this release, and nothing is proposed for removal here.

**Notes:** the CHANGELOG [0.5.28] section is curated (this PR), with both high-thread Wikidata cells disclosed as the waiver requires. The GitHub Release body is replaced from it by Release Notes after merge.

**Queued (#3422; ready tags at 233673b9):** §5 `bench-release-scaling` (v0.5.28 against py-0.5.27), `bench-release-decode-parallel` (v0.5.28 against v0.5.27) and `bench-release-in-memory` (v0.5.28). The read 0.5.27 `bench-crossover` row is retired.
- **Scaling re-armed at 0282dbd5 (a deliberate repeat; nothing was measured).** Attempt `bench-release-scaling/20261215T093017Z-233673b9a921` started at 09:30:17Z and exited 1 after 8 s with no evidence (`ended.json`). The ready tags went up while the publish CI was still running, and release-plz created `v0.5.28` only when its Release job ended at 09:31:02Z, so the recipe's `v0.5.28` argument could not resolve. The in-memory run started at 09:32Z, after the tag existed, and is running. The runner never retries an attempted exact pin, so `ready/bench-release-scaling` now points at master `0282dbd5`: `git diff --stat 233673b9 0282dbd5` shows only `bench/workstation-queue.txt`, and the releases compared come from the row's args.

**§6a reader review:** "What's new?" One-thread decoding is faster and leaner, and Python stops holding outputs twice. This is a modest result: no milestone article. The CHANGELOG answers it; no blog change warranted until the scaling readbacks land.

**Follow-ups, independently takeable (release-0-5-28-history):** read back the three queued runs, record them and verify the History views live; the downstream bump in lmmx/wikidata-pq (§6.2).

**Utility:** 3 | The first release of the owner's overnight campaign reached users: a 40% one-thread memory cut and a 36–45% Python memory cut on the principal workload.
**Incidents:** none filed. The ready tags were set before the `v0.5.28` tag existed. Lesson: queue §5 rows only once release-plz's Release job has created the `v*` tag, not just `py-*`.
