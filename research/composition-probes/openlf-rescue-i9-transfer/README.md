# OpenLF rescue: physical i9 transfer (investigation record)

Investigation `decoder-composition--openlf-rescue-i9-transfer`. This is an append-only record. The frozen rule is not here: it lives at the ready pin.

## Ready pin

- Commit `0ff7b640c45fded97a080d470c2910e4b99b39c1`, the head of #2453 (branch `bench/openlf-rescue-transfer`), CI green at that exact head.
- Frozen registration: `docs/journal/2026-12-03-openlf-rescue-transfer/registration.md` at the pin. The driver, scorer and recipe at the pin are `bench/openlf-rescue-transfer/{run.sh,screen.py,src/main.rs,physical-source-pins.json}` and `.just/openlf-rescue-transfer.just`.
- Recipe `bench-openlf-rescue-transfer`. One attempt with a 2,400 s whole-run cap and no automatic retry.

## Why a not-for-merge pin

The PR's own claim card (`openlf-rescue-i9-transfer`) was never on master. As of 6 December, master already has 12 open claims, which is `max_open_claims`, so `frontier.py check` asks for any new card to be left at `idea`. An `idea` card's implementation waits on admission, and that would leave this prepared run stranded indefinitely. The run needs nothing from master except a queue row: the runner checks out the tagged commit. It therefore proceeds as a programme investigation with #2453's head as its ready pin, as #2506 does for U9/U10. Nothing about the recipe, the registration or the decision rule changed.

## Review at the pin (6 December)

The review is https://github.com/lmmx/mibz2/pull/2453#pullrequestreview-6211665048. It verified:
- All 15 source pins match.
- Thread accounting is correct. The shipped arm uses `budget-3` plus 3 reserved threads. Research arms use `budget-1` plus the caller. Budget 1 runs sequentially in every arm.
- The complete-grid, parity and VOID gates hold, and the A/A and contrast indices are right.
- The adapter contains no unsafe code.

One non-blocking note: warmups use a fixed 120 s child timeout outside the 1,200 s measurement deadline. They remain bounded by the 2,400 s whole-run cap.

## Readback

1. Verify the bundle's SHA-256 on `evidence`.
2. Check out `0ff7b640…`.
3. Run `python3 bench/openlf-rescue-transfer/screen.py <bundle-dir> --score`.
4. Record the TRANSFERS, REGRESSES or INCONCLUSIVE verdict, or VOID, with full costs. Then record the disposition: port assessment, scoped repair or defer.

#2422's REGRESSES verdict and #2442's VM findings stay immutable.
