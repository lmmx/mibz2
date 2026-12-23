claim: none
by: claude-code
outcome: partial
evidence: run-signal run 51312270598; `bench/ab_recipe_ci.py admit` at 53cdfd57701a18b444c301d9728316d9183346f3 and 130f39a871f7ef455a20807cb79fd5832f8834d0; `bench/run_requests.py reconcile` (no `--apply`), 23 December 2026, 10:54 to 10:57 UTC

# The i9's next run: what blocks it, and 34 deferred CI runs to re-run

No i9 receipt has been published since 02:49 UTC.
**1. `bench-contended-first-touch-i9` cannot run at its pin `53cdfd57` (#3906).** There are two independent blockers:
- *The pin carries no live row for its recipe.* The workstation's own admission check refuses it: "no live row in bench/workstation-queue.txt at 53cdfd57701a". The four recipes run on 22 and 23 December after 0.5.35's History rows each carried their row at the pin.
- *The reconciler refuses its CI.* `macos (macos-15, x86_64)` was cancelled before any runner took it (runner 0, no steps).
- *Remedy:* add the row to the queue file on #3906's branch, get `ab-recipe-validation` and the exact-head review on the new head, and re-pin master's row. Re-running the macOS job alone is not enough. The registration, predictions and rule stay as frozen.

**2. `bench-decode-into-r5-i9` passes that admission check at `130f39a8` (#3899).** It has an independent `FIT TO QUEUE` (6477207149) and needs a row on master.
- *Blocked by* `hold/contended-first-touch-queue`, which owns the whole queue file until 16:01 UTC. Concurrent row grants (OPERATIONS.md, LIFECYCLE section 3) cover investigation leases only, and a whole-file lock still excludes them.
- *Remedy:* its holder releases it, or takes both rows in one queue PR. While the first-touch row waits for a new pin, the hold protects nothing that can run. Once a row can run, its hold must stay live until the ready tag is set, because the reconciler checks the lease.
- *Then:* macOS jobs were cancelled at this head too, so the reconciler would refuse it. The manual `ready` dispatch does not read those jobs.

**3. Research-only PRs run the full decoder suite.** `.github/ci_scope.py` has no scope for `research/`, so one research file selects Rust, fuzz and wheels on every platform. At 10:54 UTC, 103 runs were queued.
- *Remedy (owner sign-off and independent review):* a research scope, except paths a decoder job reads (`src/open.rs` reads the `a6b-aos6fp-ship-i9` text corpus; Cargo.toml packages `cycle-tape-emitter-i9/src/`). The file is also a release input (`bench/release_inputs.py`), so change it before a 0.5.36 candidate is pinned.

**4. Re-run obligation.** These runs were queued, not started, on PRs touching only `research/`, frontier records and notes. They were cancelled at 10:54 to 10:55 UTC to free runners for the signal (five more need nothing: CI 51310514839 and Test 51310514754 on #3912 `6e110d4e7cb0ec47cb18daa1509af3cfa2e254d6`, since merged, and CI 51311815608, Test 51311815663 and AB recipe validation 51311815622 on #3920 `5c20f5d2fd21e9aee31f3aa90f3a8c504e27d0d0`, since superseded). Light checks were left alone. Once the queue drains: `gh run rerun <id>` where the PR still has this head; a newer head needs nothing.

| PR | exact head | cancelled runs |
|---|---|---|
| #3911 | `b4832b1ba17a0a0dab7fd633792c555d08e11168` | CI 51310327629, Test 51310327652 |
| #3913 | `0a977df9b5c6e617f80e45587b33939903bf2480` | CI 51310561115, AB recipe validation 51310561029, Test 51310561031 |
| #3914 | `0e2c27d2acf5b7cd745963dacb1b4f886e986b32` | Test 51310702948, CI 51310702941, AB recipe validation 51310702847 |
| #3915 | `214f5127de8de77e8916b636eb23c11197e39504` | CI 51310794948, Test 51310795079 |
| #3916 | `407b562a8d1e0c9cdfe4f63d49b5befa59847015` | CI 51310838994, Test 51310839212, AB recipe validation 51310838869 |
| #3917 | `321d85f1fb27f3d5803d14af8018690ea176097f` | AB recipe validation 51311191067, Test 51311191059, CI 51311191162 |
| #3918 | `8f54140f0102c252b207806d2a191ea5594e5547` | CI 51311253181, AB recipe validation 51311253137, Test 51311253329 |
| #3919 | `0704af72ce43a30306ad0d5dbc6759f01161d245` | Test 51311589963, CI 51311589975, AB recipe validation 51311589881 |
| #3921 | `84af08e24136915db546faacb5b5e823520c6d55` | CI 51312116747, Test 51312116796, AB recipe validation 51312116786 |
| #3922 | `31b49baedd2a130328589f9c8952be4b806ed4a5` | AB recipe validation 51312427019, Test 51312427039, CI 51312426999 |
| #3926 | `da29a063071eeac5bb1cb0c04e004f21ee507185` | Test 51314126920, AB recipe validation 51314126957, CI 51314126859 |
| #3927 | `e215c1458f2bc5439599a5fa04f255086d0f57e3` | Test 51314375789, AB recipe validation 51314375741, CI 51314375771 |

**5. Later the same day.** The runs above were restarted at 15:17, 18:07 and 20:16 UTC, except CI 51312426999 (#3922) and the three each of #3926 and #3927, which are still owed. macOS jobs that never got a runner are not retried repeatedly.

At 22:57 to 23:01 UTC, queued research CI was holding up the overnight i9 signals (owner direction), so these were cancelled on #3940. They are owed one batch re-run if the PR still has this head: `23ce04bc5391a3c8df03f7e942c35a25101d9f9c`, CI 51458187493, Benchmark 51458187441, Documentation site 51458187460, aarch64 51458187486, Test 51458187403, walk-stats 51458187585, Miri 51458187589. CI 51456180636 was at a superseded head and needs nothing.

incidents: none
