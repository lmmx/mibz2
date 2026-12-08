# Ready-tag and queue inventory, 29 November 2026 (read-only)

Taken for the `workstation-prototype-supply` consolidation, on master `aa32a836`, origin/evidence `0f71cb1d`, with `frontier.py`'s own `read_workstation_queue_state` and `_bundle_inspect` (a scratch script, not committed). Nothing was cleared, re-tagged or dequeued.

- **State:** `replenished`. One runnable entry: `bench-release-preflight` at `5bd8e3b9` (v0.5.20 §3.5 fallback; the 513a321d run already passed, delta 2026-11-29-release-0-5-20-readback).
- **Queue entries:** 58. **Tagged and already evidenced:** 45. These are retire candidates; each queue entry stays until its pin is read and dispositioned.
- **Tagged, no evidence:** 11. Ten are old: `bench-astra-e-{narrow-short,edge-budget,scalar-cap,cap-counter}` and `bench-scalar-vs-open`, each with its `-dry` twin. The `-dry` recipes are untimed and do not submit. They sit below the evidence watermark (`RECENT_QUEUE_TAIL = 3`), so they are correctly not counted as supply. The eleventh is `bench-release-preflight`.
- **No ready tag:** `bench-astra-e-lookahead`, `bench-open-port`.
- **Ready tags with no queue entry:** 41. Forty have matching evidence. The exception is `bench-release-scaling` at `d7f1e388`: its v0.5.19 bundle `release-scaling/run-20261129T001043Z` exists, but no `commits` entry of it equals the tag commit. It is never counted as runnable, because only queue entries are.
- **hold/* tags:** none.

Full listing as printed:

```
state replenished 1 runnable ready entry(ies) without archived evidence
queue entries 58 | tagged+evidenced (retire candidates) 45 | tagged, no evidence 11 | no ready tag 2
outstanding: [('bench-astra-e-narrow-short-dry', '8c9640d8', None, False), ('bench-astra-e-narrow-short', '8c9640d8', None, False), ('bench-astra-e-edge-budget-dry', 'e00b2786', None, False), ('bench-astra-e-edge-budget', 'e00b2786', None, False), ('bench-astra-e-scalar-cap-dry', 'cafcab59', None, False), ('bench-astra-e-scalar-cap', 'cafcab59', None, False), ('bench-astra-e-cap-counter-dry', 'a7e314a6', None, False), ('bench-astra-e-cap-counter', 'a7e314a6', None, False), ('bench-scalar-vs-open-dry', '9f867e69', None, False), ('bench-scalar-vs-open', '9f867e69', None, False), ('bench-release-preflight', '5bd8e3b9', None, False)]
untagged entries: ['bench-astra-e-lookahead', 'bench-open-port']
orphan ready tags (no queue entry): 41
   ('bench-block-size-route', '80dc3534', 'block-size-route/run-20261128T140651Z.tar.gz')
   ('bench-character-stage2', '1901c3bb', 'character-stage2/run-20261125T020224Z.tar.gz')
   ('bench-character-stage2b', '8423a82b', 'character-stage2b/run-20261125T030124Z.tar.gz')
   ('bench-clock-mechanism', '1dfb11c8', 'clock-mechanism/run-20261125T042759Z.tar.gz')
   ('bench-clock-modes', '91f4e61f', 'clock-modes/run-20261128T013907Z.tar.gz')
   ('bench-cores-less-one', '53b0b225', 'cores-less-one/run-20261116T203759Z.tar.gz')
   ('bench-crossover', 'd7f1e388', 'crossover/run-20261129T002142Z.tar.gz')
   ('bench-forward-adopt', '9875c712', 'forward-adopt/run-20261128T020039Z.tar.gz')
   ('bench-forward-adopt-rescue', '575fa98a', 'forward-adopt-rescue/run-20261128T164925Z.tar.gz')
   ('bench-forward-lanes', '022e94dc', 'forward-lanes/run-20261127T223754Z.tar.gz')
   ('bench-ideal-parts', '23e11fef', 'ideal-parts/run-20261125T105502Z.tar.gz')
   ('bench-kernel-choice', '55a4a81d', 'kernel-choice/run-20261125T061204Z.tar.gz')
   ('bench-kernel-count', '97d5cfa6', 'kernel-count/run-20261125T022939Z.tar.gz')
   ('bench-lazy-cap', '67905f2d', 'lazy-cap/run-20261116T024424Z.tar.gz')
   ('bench-lazy-crossover', '809515d5', 'lazy-crossover/run-20261116T093528Z.tar.gz')
   ('bench-lazy-hint', '2e1aa39c', 'lazy-hint/run-20261116T021013Z.tar.gz')
   ('bench-lazy-occupancy', 'c2d1c682', 'lazy-occupancy/run-20261116T032432Z.tar.gz')
   ('bench-lazy-place', 'f40eb4cc', 'lazy-place/run-20261116T101100Z.tar.gz')
   ('bench-lazy-ring', '6d59769d', 'lazy-ring/run-20261116T025027Z.tar.gz')
   ('bench-recalibrate-0518', 'b4d25f64', 'recalibrate-0518/run-20261128T100510Z.tar.gz')
   ('bench-recalibrate-0519', '98cdd74e', 'recalibrate-0519/run-20261128T221506Z.tar.gz')
   ('bench-recalibrate-0520', 'acf32bcc', 'recalibrate-0520/run-20261129T124646Z.tar.gz')
   ('bench-release-scaling', 'd7f1e388', None)
   ('bench-scanner-a2-fast', '40a16165', 'scanner-a2-fast/run-20261127T233936Z.tar.gz')
   ('bench-scanner-a3-k3', 'd978dddd', 'scanner-a3-k3/run-20261128T234217Z.tar.gz')
   ('bench-scanner-contention', '8346e392', 'scanner-contention/run-20261128T065932Z.tar.gz')
   ('bench-scanner-plumbing', 'a86e5d86', 'scanner-plumbing/run-20261125T064054Z.tar.gz')
   ('bench-split-051', '02b6fb56', 'split-051/run-20261116T145423Z.tar.gz')
   ('bench-stop-walk', 'f3baa922', 'stop-walk/run-20261116T162328Z.tar.gz')
   ('bench-stop-walk-counters', 'bef10e07', 'stop-walk-counters/run-20261116T181905Z.tar.gz')
   ('bench-supplied-codes', '5e5495c5', 'supplied-codes/run-20261124T131518Z.tar.gz')
   ('bench-text-knee', 'af7ff482', 'text-knee/run-20261127T172728Z.tar.gz')
   ('bench-w12', 'ad59af94', 'w12/run-20261116T222857Z.tar.gz')
   ('bench-w12-at-7', 'cfadca17', 'w12-at-7/run-20261117T094130Z.tar.gz')
   ('bench-w12-stores', '30515bd3', 'w12-stores/20261117T073447Z.tar.gz')
   ('bench-workers-at-cores', 'a6ab8cee', 'workers-at-cores/run-20261117T083701Z.tar.gz')
   ('bench-workers-confirm', '8a364322', 'workers-confirm/run-20261117T092105Z.tar.gz')
   ('bench-workers-level3', 'b0ccb40e', 'workers-level3/run-20261117T101655Z.tar.gz')
   ('bench-workers-low', 'c23fcb19', 'workers-low/run-20261117T073612Z.tar.gz')
   ('bench-workers-sweep-low', 'b336315a', 'workers-sweep-low/run-20261117T102836Z.tar.gz')
   ('bench-workers-window', '6bb93e21', 'workers-window/run-20261116T223800Z.tar.gz')
hold tags: []
```
