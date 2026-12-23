# Research-flow replay: frozen question, contract and decision rules

Claim `anticipatory-research-flow`, Stage 1. Frozen 13 December 2026, before any replay of the
held-out period below was run. This file is append-only: later amendments go in a dated section
at the end and never rewrite a rule that a recorded result was scored against.

## Question

On the physical workstation, does a forecast of uncovered machine minutes built only from what was
observable at the decision time (running work's remaining service, plus recorded queue supply)
predict the actual uncovered minutes over the next H minutes better than the simpler signals the
frontier already has or could trivially have?

This is observational replay, not counterfactual simulation of a different policy. It decides only
whether a read-only **shadow** forecast is worth showing and later reading back. It changes no
priority, launch, queue, ownership or spending.

## Contract

- Implementation: `frontier/tools/research_flow.py`, schema `research-flow/1`. Stdlib only;
  deterministic; output is canonical JSON (sorted keys, fixed rounding to 3 decimal places).
- Decision points: every recorded run start `t` with `since <= t` and `t + H <= cutoff`.
- Information at `t`: `prefix(snapshot, t)` only. Run ends, outcomes, admissions and withdrawals
  later than `t` are invisible. Service estimates are medians of runs that had *returned* by `t`
  (same recipe family, else all), as in the 29 November journal replay.
- Actual outcome: minutes in `[t, t+H)` covered by the union of recorded run intervals. A window
  that overlaps a run without a recorded end is **censored** (counted, not scored).
- Unknown: a running job past its estimate, a supply item with no estimate, an undated record, or an
  availability record of `unknown`/`offline` makes the forecast `unknown`/`offline`. Unknown points
  are counted and reported, never scored as zero gap.
- Horizons H = 60 and 90 minutes. Gap threshold 15 minutes for the binary signal.

## Predictors compared at the same decision points

1. `reactive`: pressure iff no pending (queued, unconsumed, unblocked) supply exists besides the
   running job. Binary only. This is the shape of the current `workstation_pressure` predicate.
2. `constant`: pressure always. Binary only.
3. `one_run`: predicted gap = max(0, H - remaining service of the running job).
4. `coverage` (the forecast): predicted gap = G_H(S), the idle minutes of a serial
   work-conserving replay of running plus pending supply.

## Data split

- Training / development: `frontier/flow/november.json` (the 29 November fixture, re-expressed in
  schema 1). Its numbers were already seen in the journal and are not evidence of anything new.
- Held-out: workstation receipts on `origin/evidence` from 2026-12-03T00:00:00Z to the frozen
  snapshot cutoff, with admissions reconstructed from `origin/master` history of
  `bench/workstation-queue.txt`, frozen as `frontier/flow/december.json` with its source pins.

## Decision rules (held-out, scored once)

- **SHADOW-USEFUL** at a horizon iff, over scored points, all of:
  (a) `coverage` MAE < `one_run` MAE;
  (b) `coverage` F1 for gap >= 15 >= max(F1 of `reactive`, F1 of `constant`);
  (c) at least 10 scored points and at most half of uncensored points unknown.
- **NOT-DISTINCTIVE** if (a) holds but (b) fails: the forecast estimates minutes better but does not
  signal better than the constant or reactive rule. A simpler controller wins for signalling.
- **STOP (shadow)** if (a) fails.
- **INSUFFICIENT** if (c) fails.

Stage 1 integrates the shadow line in `brief` regardless of the verdict, because it is read-only
and its prospective readback is the Stage 2 evidence; the verdict is recorded and governs only
whether a Stage 2 effective-priority projection may be proposed. No Stage 2 change follows from
this file alone: Stage 2 still needs prospective shadow readback and the two independent
adversarial records the claim requires.

## Known limitations (stated before the data)

- Queue rows have no pin, and mutable ready-tag history is not reconstructed: a queued row counts
  as pending from its first appearance on master until a run of that recipe starts or the row is
  removed. A row whose ready tag was not yet set is wrongly counted as supply (over-credit).
- Commit time on master is a proxy for when supply became runnable.
- Cooperative attempts that yield between batches are counted busy from start to recorded end.
- One workstation; machine availability is not recorded, so it is `assumed` available. That is
  reported, never silently treated as observed.

## Amendment, 13 December 2026 (before any held-out replay was run)

Freezing the held-out snapshot showed 56 queue rows already present at the window start
(2026-12-03), many dating from November. Whether they had run is unobservable from receipts that
begin on 3 December, and crediting them would make every forecast zero gap. The adapter therefore
records rows present at the window start with `blocked = "present before the window; consumption
unobservable"`: listed, never credited. A row added (or re-added) inside the window is credited as
before. This was decided from record counts only; no held-out forecast, actual gap or score had been
computed. The decision rules above are unchanged.

## Amendment, 13 December 2026: prospective record and readback (frozen before any readback)

Stop test (5) asks for the actual shadow and its later observed outcome, persisted with exact
evidence. The protocol, fixed here before any prospective record had been read back:

- **Record.** After fetching `origin/master` and `origin/evidence`, `research_flow.py record >
  frontier/flow/prospective/<at>.json` (`<at>` as `YYYYMMDDTHHMMSSZ`; schema `research-flow-prospective/1`) stores the shadow
  forecast exactly as `brief` computes it at `at`: the same snapshot, the same runnable queue
  projection, per horizon its state, coverage gap, one-run gap, reactive signal, supply with pins,
  and the evidence and master pins with the input digest. An unknown queue state is recorded as an
  unknown forecast with its reason. A recorder commits every record it makes and makes it without
  regard to its forecast; a record is never edited, replaced or withheld after its value is seen.
- **Readback.** `research_flow.py readback FILE...` reads receipts from a freshly fetched
  `origin/evidence`. A window `[at, at+H)` is `pending` until `READBACK_GRACE` = 60 minutes after it
  closes (receipts are pushed after the fact), `censored` if a run overlapping it has no recorded
  end, and otherwise `observed`, with the actual uncovered minutes computed as in the held-out replay.
  Readback writes nothing into a record; its output goes in a separate readback file citing the
  record's digest and the evidence pin it read.
- **Scoring.** Records are taken earliest first, skipping any less than `SPACING` = 90 minutes after
  the last one kept, so scored windows are disjoint at both horizons; every record is counted. The
  verdict is the held-out rule above, applied per horizon to observed windows with state `ok`
  (unknown counts against condition (c)). Fewer than 10 scored windows is INSUFFICIENT.
- **What it decides.** Exactly what the held-out verdict decides: whether a Stage 2 projection may
  be proposed, never a live change by itself. The two independent adversarial records remain required.

The only readback run before this was frozen was a mechanical check of the code on one synthetic
record at 2026-12-12T12:00:00Z (outside any record set); it is not a prospective record and is not
scored.
