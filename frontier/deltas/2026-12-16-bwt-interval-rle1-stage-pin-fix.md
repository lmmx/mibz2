claim: decoder-composition--bwt-interval-rle1-tilecrc-spell
by: antigravity
outcome: partial
evidence: PR #3481 review 6382142761 (`NOT FIT TO QUEUE` at `86c71c9ef3866febe38ead1ff1dafe266ee64a2a`, Reviewer instance `afd858bb087ca997`), commit `34f82d25ac29caa6ae7a80836998d27161677b6f`, research/composition-probes/bwt-interval-rle1-tilecrc-spell/i9/stage.py, bench/cooperative/bench-deferred-interval-tour-i9.json

Independent exact-head review `6382142761` of PR #3481 at `86c71c9ef386` verified all compiled-child, whole-output scorer, malformed-input parity, safety (`#![forbid(unsafe_code)]`), and route-activation checks cleanly, but returned `NOT FIT TO QUEUE` for a single hard merge blocker: `i9/stage.py` archived `INPUTS` (`src/`, `examples/`, etc.) from `HEAD` rather than pinning `roles.baseline` (`a264d6e965dd982982eafc67d75472ea60091b70`), which causes `validate-bench-deferred-interval-tour-i9` (`ab-recipe-validation`) to fail immediately upon merging onto post-`#3577` `origin/master` (`fused`, `qbase`, and `qearly` all fail to stage).

Remediated under `decoder-composition--bwt-interval-rle1-tilecrc-spell`:
- Pinned `BASELINE = "a264d6e965dd982982eafc67d75472ea60091b70"` and `SRC_TREE = "e5899f22d6c01ed581c0dabf81cb70fa24aa944d"` in `i9/stage.py` with shallow-checkout `git fetch --no-tags --depth=1 origin BASELINE` fallback (matching `prefix-budget-placement/transfer.py`), archiving `INPUTS` from `BASELINE` and probe overlays from `HEAD`.
- Merged `origin/master` (`164a3078c`, resolving `.just/bench.just` tail append after `#3497`) and aligned `i9/score.py:carry()` to verify pinned `BASELINE_SRC_TREE` (`e5899f22...`) plus non-src/harness carry.
- Refreshed `roles.candidate` in `bench/cooperative/bench-deferred-interval-tour-i9.json` to `34f82d25ac29caa6ae7a80836998d27161677b6f`.

Next: fresh independent exact-head review by a distinct reviewer instance (no self-certification), followed by exact-head merge, `--queue-row bench-deferred-interval-tour-i9`, and ready signalling.

Utility: 3 | Prevents post-merge master ab-recipe-validation breakage after #3577 while keeping all four compiled i9 arms bit-exact against released 0.5.31.
