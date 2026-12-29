# The second i9 attempt of bench-frame-demand-i9

The first attempt, at 521a6f5942f1ee9495a891f386d82c6df3bee8ef on 29 December 2026, was a setup failure. A reboot had
reset `perf_event_paranoid` from 0 to 4, so the recipe could not read the memory counters and stopped at its machine
check. No arm was decoded, counted or timed, and no result was seen
([readback](../../../frontier/deltas/2026-12-29-frame-demand-readback.md)).

The registration in [frame-demand-i9](../frame-demand-i9/README.md) allows no retry, including after a startup failure.
On 29 December 2026 Louis restored counter access and authorised one fresh attempt at the same reviewed candidate, with
unchanged measurement and acceptance gates. That lifts the rule against a second attempt once, for this one. Nothing else
in the registration changes. There is no further attempt whatever this one returns.

The queue runner never repeats a commit it has attempted, so this attempt needs a commit of its own. It is 521a6f59 with
current master merged and this file added. Every file named in `../frame-demand-i9/SHA256SUMS` is unchanged, and so is
`src/`. The statement in the registration that master's src tree must be d5dde8bbe19f628e9aa7d9756bcc86975d3fe31b at the
start still holds.
