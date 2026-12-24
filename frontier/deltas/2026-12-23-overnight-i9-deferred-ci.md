claim: front-ranks-i9-queue
by: front-ranks-i9-queue
outcome: partial
evidence: #3953; ready tags for bench-stream-source-pool-i9 (2d864b5a), bench-front-ranks-i9 (7e5f5508) and bench-contiguous-large-output-i9 (37026838)

# Three i9 runs signalled overnight, and the CI runs still owed

The runs listed in `2026-12-23-i9-path-and-deferred-ci.md` were restarted at 15:17, 18:07 and 20:16 UTC, except CI 51312426999 (#3922) and the three each of #3926 and #3927, which are still owed. macOS jobs that never got a runner are not retried repeatedly.

At 22:57 to 23:01 UTC, queued research CI was holding up the overnight i9 signals (owner direction), so these were cancelled on #3940. They are owed one batch re-run if the PR still has this head: `23ce04bc5391a3c8df03f7e942c35a25101d9f9c`, CI 51458187493, Benchmark 51458187441, Documentation site 51458187460, aarch64 51458187486, Test 51458187403, walk-stats 51458187585, Miri 51458187589. CI 51456180636 was at a superseded head and needs nothing.

incidents: none
