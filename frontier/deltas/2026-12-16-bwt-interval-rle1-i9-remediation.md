claim: decoder-composition--bwt-interval-rle1-tilecrc-spell
by: antigravity
outcome: partial
evidence: PR #3481 review 6380461997 (`NOT FIT TO QUEUE` at `9fccbaef0b383fb4b366bed1f7a672886a15d9b4`, Reviewer instance `3eac59e254394a30`), research/composition-probes/bwt-interval-rle1-tilecrc-spell/i9/score.py, research/composition-probes/bwt-interval-rle1-tilecrc-spell/i9/test_score.py, research/composition-probes/bwt-interval-rle1-tilecrc-spell/i9/validate.py, research/composition-probes/bwt-interval-rle1-tilecrc-spell/i9/stage.py, research/composition-probes/bwt-interval-rle1-tilecrc-spell/i9/child.sh, research/composition-probes/bwt-interval-rle1-tilecrc-spell/i9/driver.rs, bench/cooperative/bench-deferred-interval-tour-i9.json

Independent exact-head review `6380461997` of PR #3481 at `9fccbaef0b38` returned `NOT FIT TO QUEUE` for two blockers: (1) `i9/score.py:verify()` required streaming-only `last_byte_s` (absent from whole-output `ab child` JSON, causing deterministic `KeyError: 'last_byte_s'` identical to `#3576`), and (2) `bench-deferred-interval-tour-i9.json` omitted a matched `#3491 fused` control arm needed to establish `Q3` against `#3491` alongside frozen `0.5.31` stock.

Remediated both blockers cleanly under `decoder-composition--bwt-interval-rle1-tilecrc-spell`:
- Removed streaming-only `last_byte_s` from `i9/score.py:verify()`; validated `api_s`, `read_s`, `verify_s`, `wall`, `cpu`, `rss_kb`, `termination == "success"`, exact hashes, and `read_s + api_s + verify_s <= wall + 0.000052`.
- Added end-to-end `score.verify()` unit tests (whole-output schema, missing fields, impossible timing, hash mismatch, batch overrun, all verdict branches) in `i9/test_score.py` and live compiled-child JSON -> `score.verify()` end-to-end verification in `i9/validate.py`.
- Added matched `#3491 fused` (`direct-spell-fused-clmul-settlement/candidate.patch` + `tests.rs` on unchanged 0.5.31 `a264d6e96`, `MODE_FUSED`) as a 4th reference arm (`stock`, `fused`, `qbase`, `qearly`), calibrated `batch_seconds = 1000` / `budget_seconds = 2000` (`expect=34m`) against `#3491`/`#3502` 4-arm i9 receipts, pinned `candidate.patch`/`tests.rs` in `score.py --carry`, and separated standalone `.31` acceptance (`ADVANCE-QEARLY-VS-STOCK`) from beating `#3491 fused` (`ADVANCE-QEARLY-BEATS-FUSED`).

Next: fresh independent exact-head review of the repaired head by a distinct reviewer instance (no self-certification), followed by exact-head merge, `--queue-row bench-deferred-interval-tour-i9`, and ready signalling.

Utility: 3 | Eliminates the #3576-class scorer crash before i9 spend, proves live compiled-child scorer compatibility in CI, and adds the matched #3491 fused reference arm requested for physical qualification.
