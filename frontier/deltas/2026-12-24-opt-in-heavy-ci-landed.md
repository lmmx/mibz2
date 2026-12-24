claim: opt-in-heavy-ci
by: claude-code
outcome: partial
evidence: docs/notebook/2026-12-23-opt-in-heavy-ci/README.md; https://github.com/lmmx/mibz2/pull/3955

**What landed:** #3955, as bd5281b7 on 24 December 2026, at the head f34a3c10 that review 6490090015 found fit. The gate had 38 rows validated and one check omitted. `aarch64.yml / tests (macos-15)` was excepted: no runner took it.

**What's next:** the "after" latency, from a comparable day, in the notebook. This claim closes with it.

**Left for later** (the same review): if GitHub takes over 10 seconds to create a head's first run, a label set in between is withdrawn, though its heavy runs exist there. It fails closed, and asking again clears it. Looking for a heavy run at the head before comparing times would remove it.

**For pull requests in flight:** merge master, push, then `python3 .github/coordination/coord.py ready --pr N --sha SHA`.

**Incidents:** none
