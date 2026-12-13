claim: continuation-watch-disposition-fence
by: claude-code
outcome: done
evidence: master fac5547b9f8d9c3a229ba1374e20e2ea285ac922; frontier/tools/continuation.py last changed at 4313d2489c (#2526); offline MemoryStore reproduction of all six interleavings

**Decision:** retain and admit to `open`. The defect is live on master fac5547b9f: with a `watch` probe in flight, a `resume` that acquires (and optionally a `done`) is followed by the watcher's write, which sets `state` to the probe's ready, failed or superseded while keeping `acquired_session` and, after `done`, `disposed_at`. All six combinations (three observations, with and without `done`) reproduce: the watcher's only check before `_apply` is its own `waiter_session`, and `resume` never clears the waiter. A ready overwrite strands the holder (`done` refuses as unacquired) and reopens a finished dependency to a second `resume`. Question and stop test unchanged.
**What's next:** after this lands, an ordinary `claim continuation-watch-disposition-fence`, the frozen MemoryStore fixtures, then the fence in `watch` and the history delta the done_when asks for.
**Regulates:** ownership, recovery (continuation keys are exclusive execution handles).
**Incidents:** none
