# Queueing bench-contended-first-touch-i9

Production lane, owner direction of 23 December 2026 (research; no production or release change): a queue-only branch,
an independent exact-head recipe review, the ordinary signal and a verified started receipt.

* The research branch carries the recipe and PREDICTIONS.md, frozen before the run. The queue-only branch adds the run
  card and the pinned row behind the release rows.
* The decoder under test is v0.5.35 (`de62367f42d7912b58bc93cbffe32e556aa2a11a`) unmodified; one attempt per pin.
* Predictions and rule do not change after review; a changed reading would be a new recipe, not a retry.

## Row at the pin

The ab-recipe-validation gate validates only a recipe with a live row at the signalled commit, so this branch carries the
recipe's row in `bench/workstation-queue.txt`. It was added bare (as the PMU split's branch did) and then took master's
pinned form when master was merged in, because both added the row at the same place and GitHub starts no pull-request
checks while a pull request conflicts. The queue-only change moves the row's `pin=` and `review=` to this branch's
reviewed head; the signalled head's own row names an earlier pin. The row is retired by the readback and the branch takes
master's retirement when it merges.
