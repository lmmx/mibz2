claim: pinned4-lazy-retune-0526
by: claude-code
outcome: partial
evidence: PR #3312; origin/evidence 6f855e8c recalibrate-0525-osf/run-20261213T235705Z.tar.gz sha256 1da21c8c4b5d440e62f9ce2cef08170d2edff225e70f09359952bd6a80c32283 (re-verified; pin.txt a69b94ad; pinned-verdict.txt)

**What was asked:** implement the 0.5.25 recalibration's pinned-4 lazy 3/12 ADOPT for 0.5.26 (owner direction #3311, item 3; claim registered in #3308), then carry it through C6 review, CI and a §3.5 gate.
**What I found:** the bundle re-verifies and its `pinned-verdict.txt` reads exactly as the card states: `mibz2-occ-3-12` over `mibz2-oce-3-12` at pinned 4, Wikidata x4 0.6707 [0.6604, 0.6812] (Holm p 3.10e-15, memory 0.537), text 1.0117 [0.9930, 1.0308] and random 1.0034 [0.9877, 1.0193] inconclusive; VERDICT ADOPTS, THE CHOICE at 4. The reverse of #2709 applies cleanly to current master, so the change is #2703's code exactly: `trim_cell` at 4 returns `(TRIMMED_AT_FOUR, true)`; workers 3 and window 12 unchanged; only the kernel moves from `Cells` to `OpenCells`.
**What changed:** `src/parallel.rs` and `tests/service_default.rs` (code identical to #2703; comments re-cite the 0.5.25 bundle and keep the 0.5.24 gate failure and revert); the card goes idea -> review with PR #3312 (consolidation: retain, the owner named it for 0.5.26); ledger row 3312. `cargo test --release` and `cargo fmt --check` pass locally.
**What's next:** (1) one independent C6 review of #3312 against the recalibration verdict by a different agent (RULES O2): read the diff, `pinned-verdict.txt` in the bundle and #2703/#2709, leave a delta; (2) CI paired bench; (3) author merges; (4) §3.5 preflight on the retuned candidate (or the composed 0.5.26 candidate that contains it) against 0.5.25, text 4T the known risk cell. A FAIL is reverted byte-identically and recorded, never re-run (frozen stop test).
**Caveats:** the CI runner is not pinned to four i9 cores, so CI's paired bench cannot exercise this cell (the trim reads the i9 machine only); the gate is the §3.5 preflight.
**Incidents:** none
