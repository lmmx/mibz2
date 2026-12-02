claim: performance-tradeoff-pressure
by: claude-code
outcome: partial
evidence: master b7f148af (classifier from #2293, 83d71f3e); tests/test_performance_tradeoff.py (44 -> 50 tests); `performance_tradeoff.py replay tests/fixtures/performance_tradeoff` output unchanged for #1819 and #2274

**What was asked:** done_when items (2) and (3) left by the classifier delta
(`2026-12-02-performance-tradeoff-classifier.md`). Item (2) is CI coverage. Item (3) is an
independent read of the classifier's authority and gate semantics before activation. A
different session did this read from the code, the fixtures and PERFORMANCE-POLICY §2/§2a,
without the author's notes.

**Authority: holds.** The module is inert. It makes no subprocess, network or file-write call
and nothing in `frontier/tools/` imports it. Every output is a `Disposition` record. No path
accepts a loss, mutates a verdict, dispatches a run or creates a gate. The §2a authorisation
applies only to an exact candidate SHA, its listed cells and `max_ratio`, so it cannot
transfer to another candidate. The 5-10% secondary band goes to an assessment that applies
§2 rule 3's 2x-gain condition, never directly to admission.

**Gate semantics: three defects, all fail-open, now fixed with tests:**
1. *Trade-off veto drew on failed gain gates.* `vetoed` matched cells to every failed gate,
   and the `gain` kind is allowed through. A primary cell that spans parity, at the same
   corpus/thread as a failed `rss interval below` gate, was reported as part of the
   "isolated secondary veto" and set the `worst` ratio used for routing. The veto now comes
   from `secondary-timing` gates on secondary corpora only.
2. *A declared primary control escaped the primary-loss screen.* `_screen` dropped
   `control` cells before testing established harm. The #2274 adapter declares controls by
   thread count, so text/1 and wikidata/1 are controls there. A control whose interval lay
   wholly above 1.0 was therefore ignored, although §2a's second class requires "no
   established primary timing harm". Such a cell is either instrument bias or genuine harm,
   and the declaration cannot decide which. It is now `unknown`.
3. *Gate kind ignored corpus class.* A "secondary wall" gate on `text` or `wikidata`
   (target summary), or a `secondary_losses` row on a primary corpus (local summary), was
   read as a secondary veto. A kind that disagrees with its corpus class is now `other`,
   which fails closed (`unknown`) in both classes. In the escalation class an `other` gate
   was previously a negative decision (`none`) and is now `unknown`.

**Observations for activation (not changed here):**
- `load_manifest` does not read `context.dispositions`. Relief therefore works only when a
  caller supplies dispositions in `Context`. The live observer must read them from durable
  records.
- The authorisation is keyed to the exact SHA `0e422376`. A rebased §2a candidate for
  segmented scratch would route to `needs_louis` rather than `production-admission` if its
  own target run were above 1.10. That is narrower than §2a ("decide without asking
  again"). Widening the authorisation's scope is an owner reading, not something to infer.
- The fixtures' context records the blocker as `segmented-scratch-decoupled-flush-rescue`.
  That claim is now `done` (VM STOP) and `segmented-scratch-rss-trim-rescue` is held (until
  2026-12-03T00:55Z). The fixture is a frozen snapshot; the live hook must read the current
  holds.

**What changed:** the three fixes and six tests (50/50 pass). frontier.yml now runs the suite
on PRs that touch `frontier/tools/`, its fixtures, its test or the workflow. The claim's
`owned_paths` now include `.github/workflows/frontier.yml`, which no live hold owns.

**What's next:** (1) the brief hook in `pressure_relief.brief_lines`, after
`bootstrap-recovery-admission` (codex, PR #2291) releases `pressure_relief.py`, with a live
observer reading current pins, holds, queue and dispositions. (2) One focused read of that
hook and of the four tightenings above by a different agent. The rest of the classifier has
now had its independent read.
**Sensed:** CODE RED had one takeable remedy (take-review #2253). It overlapped
`bootstrap-recovery-admission`'s live paths, so I lost the draw. I also lost
`segmented-scratch-rss-trim-rescue` to another Claude session by seconds.
**Incidents:** none
**Utility:** 2 | Closes three fail-open paths in a P1 sensor before activation and brings its suite under CI; activation itself stays blocked on a live hold.
