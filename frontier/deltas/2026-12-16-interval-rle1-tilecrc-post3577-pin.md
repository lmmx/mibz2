claim: decoder-composition--interval-rle1-tilecrc-production
by: antigravity
outcome: partial
evidence: [review 6381006552](https://github.com/lmmx/mibz2/pull/3497#pullrequestreview-6381006552), [stage.py](../../research/composition-probes/interval-rle1-tilecrc-production/stage.py), [score.py](../../research/composition-probes/interval-rle1-tilecrc-production/score.py), [i9 plan](../../bench/cooperative/bench-interval-rle1-tilecrc-i9.json)

Remediated the single blocking defect from independent exact-head review `6381006552` (`Verdict: NOT FIT TO QUEUE` at `dca6f3e5bd15706388f580d7cedd8c3558dab1df`, reviewer instance `323f4d80f7d22759`) and merged fresh `origin/master` (`645f24b2b5bb`, carrying `#3577` `631ac4bf1da8`).

- **Blocker fixed:** `stage.py` previously archived `src/` from `HEAD`, so merging PR #3497 onto post-`#3577` `origin/master` would immediately break `ab-recipe-validation` (`AssertionError: open.rs construct_capped sig: expected 1 match, found 0`). Updated `stage.py` to archive `src/` from pinned `v0.5.31` `BASELINE = a264d6e965dd982982eafc67d75472ea60091b70` (`SRC_TREE = e5899f22d6c01ed581c0dabf81cb70fa24aa944d`), with shallow-checkout `--depth=1` fetch fallback matching `#3502` (`cross-stage-whole-output-survival/transfer.py`).
- **Carry check updated:** Updated `score.py:carry()` to verify `roles.baseline:src == e5899f22d6c01ed581c0dabf81cb70fa24aa944d` alongside exact carry of `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `examples`, `bench/*.py`, and all frozen probe files across `baseline -> candidate -> pin` and working tree.
- **Unchanged core:** Zero edits to `src/`, `Cargo.toml`, `Cargo.lock`, `child.sh`, `validate.py`, `interval_rle.rs`, `tour_ext.rs`, `build_probe.py`, `ab_driver.rs`, `tests.rs`, or the frozen 8-arm 2x2 i9 grid and decision rule.
- **Next:** Fresh independent exact-head review of the new repaired head (no self-certification by repairer), followed by merge to `master`, queue-only completion PR (`--queue-row bench-interval-rle1-tilecrc-i9`), and `ready/bench-interval-rle1-tilecrc-i9` signal.

incidents: none
