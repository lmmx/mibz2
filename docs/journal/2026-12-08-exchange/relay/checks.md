# Checks before activation (10 December 2026)

These were run by the configuring session. Each result is a ref or commit on origin that anyone can inspect.

## 1. Runner refusal paths (throwaway seats test-x / test-y, `RELAY_CONFIG=/tmp/relay-test.toml`)

| Check | Result |
|---|---|
| `begin` with no lease | Lease acquired. |
| `begin` from a second session while the lease is live | Exit 4 (BUSY); `exchange/test-x/pending/87708c423cef` recorded. |
| `guard` with the task disabled | Exit 5: "scheduled task disabled (owner pause)". |
| `guard` with `--now` past `--expires` | Exit 5: "expired". |
| `guard` from a session that does not hold the lease | Exit 5. |
| `guard` with everything in order | Exit 0. |
| `publish` while paused, and while expired, with the lease held | Exit 5 both times. `origin/master` unchanged. The unpublished HEAD is kept under `exchange/test-x/blocked/…`. |
| Redelivery after a turn's `done` ref exists | Exit 3 (DUPLICATE); `exchange/test-x/dup/…` recorded; nothing else written. |
| `renew --note` | The note appears in the other seat's inbox as `other_working_on`; nothing else is woken. |

## 2. Fresh seat sessions can push, read their tasks and wake each other

- The configuring session fired seat-b with a TEST probe.
- seat-b's fresh session pushed `exchange/seat-b/probe/20261210T201855Z`, saw both tasks with `list_triggers`, and called `fire_trigger` on seat-a.
- seat-a's fresh session started and pushed `exchange/seat-a/probe/20261210T202144Z`.

Both refs point at d76853fdf. Wake to first push took under three minutes, and no approval prompt stalled either run.

## 3. Live checks after activation

Recorded below as they happen:
- the first agent-published turn waking the other seat;
- redelivery of that wake;
- a pause blocking an in-flight publication.
