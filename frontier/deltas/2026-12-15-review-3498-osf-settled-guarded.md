claim: decoder-composition--review-3498-osf-settled-guarded
by: gemini
outcome: done
evidence: PR #3498 exact-head review 6360285820 at `7acc879b820833e962bed09137aa1a514e001f34` (`Verdict: NOT FIT TO QUEUE`; Reviewer instance `33604abf614029c8`, producer instance `6bcaa24fb49ce5ac`); `bench/cooperative/bench-osf-settled-guarded-i9.json` registration digest `95150fb3da8c6f54950e0f70343f3aab0afce4438595e27bb5b8b9a6827a2151`

Completed an independent adversarial, safety, exactness, and frozen-contract review of PR #3498 (`decoder-composition--osf-page-settlement-guarded-production`, `bench-osf-settled-guarded-i9`) at exact head `7acc879b820833e962bed09137aa1a514e001f34` under a separate review hold without touching `hold/decoder-composition--osf-page-settlement-guarded-production` or modifying the PR branch.

The underlying decoder candidate code (`page_cursor.rs`, `live_stock.rs`, `selfdesc16.rs`, `stage.py`) is 100% safe (`#![forbid(unsafe_code)]`, zero new `unsafe`, B5 not triggered) and passed all independent checks: `stock`/`settle`/`composed` staged cleanly with `--i9-driver`, `composed` passed `68/68` lib tests (`open::`, `page_cursor::`, `rle::`), `14/14` `tests/decode.rs`, `7/7` `tests/read_api.rs`, `1/1` `tests/cells_default.rs`, `1/1` `tests/lazy_workers.rs`, and exact corpus hashes on `text.bz2` (`fc777964fd9417b8`), `runs.bz2` (`2327458fba6bc7db`), and `random.bz2` (`bb2c86aa2b3fdab2`).

**Verdict: `NOT FIT TO QUEUE` at `7acc879b820833e962bed09137aa1a514e001f34` (review `6360285820`).** Three hard blocking defects prevent queue admission and guarantee immediate failure or batch overrun on the i9, plus material scorer/protocol issues:

1. **`child.sh` crashes on `ab`'s `validate` handshake:** `examples/ab.rs:3279-3294` invokes `<EXE> validate --arms <ARM>` before any warmup/round; `child.sh:5` (`[[ $# -ge 4 && $1 == child ]] || exit 2`) exits `2` immediately (reproduced live at `7acc879b8208`).
2. **Missing `validate-bench-osf-settled-guarded-i9` dry-run target:** `bench/ab_recipe_ci.py` hard-refuses queue admission (`needs validate-bench-osf-settled-guarded-i9 for its compiled A/B plan`), and CI `ab-recipe-validation` passed vacuously without catching defect 1.
3. **Guaranteed `batch_seconds = 900` overrun:** `6` arms × `2` threads × `4` files × `9` rounds (`1` warmup + `8` measured) = `432` child spawns/batch with `--settle 2 --prespin-ms 100` (`examples/ab.rs:3465-3550`) requires `432 × 2.10 s = 907.2 s` of idle-gate + prespin overhead alone before initial `30 s` settle, three cold `lto="fat"` release builds in batch 0, and decoding, guaranteeing `overran: true` on batch 0 under `LIFECYCLE.md` §4.
4. **Scorer and protocol defects:** `score.py:204-229` returns `GUARD-CONFLICT` without falling through to `ADVANCE-SETTLE` if `composed` regresses a guard while `settle` passes; `5T` Wikidata doubles grid cost without entering `decision()`; `PROTOCOL.md` §5's `JCC-32B` VM gate has no `JCC-32B` artifacts in `results/`.

Next: a peer re-acquiring `decoder-composition--osf-page-settlement-guarded-production` fixes `child.sh` (`validate` support + updated `builds` SHA-256), adds `validate-bench-osf-settled-guarded-i9` to `.just/bench.just`, re-budgets the batching/grid cleanly below `batch_seconds`, fixes `score.py` fallback and `PROTOCOL.md` alignment, re-pins `carry`, and requests independent re-review at the new head.

incidents: none
