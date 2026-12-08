claim: bundle-pin-provenance
by: claude
outcome: done
evidence: bench/bundle.sh; tests/test_frontier.py test_r2r_08c (fails against master's bundle.sh, passes with the fix); bench/test_submit.py BundleRecordsCommit 3/3; tests/test_frontier.py 144/144; incident 2026-11-30T012600Z-656beb (receipt `tracked`, #1705)

**What was asked:** make every workstation bundle name the commit it ran at, so `_bundle_inspect` can match `bench-release-scaling`'s bundle to its ready pin (frozen stop test, items 1-4).
**What changed:** `bench/bundle.sh`, which every recipe ends with, writes the checkout's HEAD (under the queue, the ready tag's commit) to `DIR/commit.txt` when DIR holds no `commit.txt`, `commits.txt` or `provenance.json` anywhere. It follows the rule it already used for `toolchain.txt`. A pin the recipe recorded itself is left alone. Outside a git checkout nothing is written and the bundle still packs.
**Stop test:**
- (1) `test_r2r_08c` runs the real `bundle.sh` in the fixture checkout at the `v0.5.18` tag commit over release-scaling's normal outputs only, and archives the tarball on a fixture `origin/evidence`. The release card then reads "release-scaling evidence archived".
- (2) The same outputs packed outside any checkout carry no pin file. The card stays "pinned at … awaiting i9 bundle": there is no timestamp or console fallback.
- (3) Every `.just/` recipe that calls `bench/bundle.sh` yields a 40-hex pin, because the fallback sits in `bundle.sh` itself (`BundleRecordsCommit`: an unpinned scratch dir gains HEAD).
- (4) The queue-sensor and result-to-release suites are unchanged and pass: `tests/test_frontier.py` 144/144.
**Why no measurement changes:** the file is written after the recipe has measured, only when no pin exists. Six historical frozen recipes list `bench/bundle.sh` among their `measured=` inputs (`.just/bench.just` 547, 642, 736, 857, 1004, 1177). They run at their ready tag's commit, so they use that commit's `bundle.sh`. Each also writes its own `commits.txt`, which suppresses the fallback.
**Not chosen:** editing `bench-release-scaling` in `.just/bench.just`. `release_preflight.classify_paths` marks `.just/` performance-relevant and fails closed, so the edit would invalidate release-0-5-22's candidate pin. `bench/` is classified non-performance.
**What's next:** bundles already archived stay unmatched, and readback retires their lines. 0.5.22's post-tag scaling bundle should clear without a manual dequeue; whoever reads it back can confirm.
**Incidents:** none
**Utility:** 3 | one missing file sat under four sensors (release card, ledger, tail bound, pulse barrier) at every release.
