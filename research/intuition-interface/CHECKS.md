# Verification record

28 December 2026. Python 3.12.14, rustc 1.90.0, Chromium through Python Playwright. All results refer to the standalone experiment.

| Check | Observed |
|---|---|
| `python3 verify.py --source ../mibz2-reference --rust` | The checksums matched, as did the pinned Rust excerpt and both fixtures. Selection agreed on 2,572 cases. All 8,186 retained arrows agreed in the two directions. |
| `python3 -m unittest -v` | 19 passed. This includes negative controls, edit laws, readback of the six-place display, scoped counterexamples and all nine build products in two subprocesses with different hash seeds. |
| `python3 check_page.py --browser /usr/bin/chromium` | Both cuts passed at widths 360 and 1080. Checked hidden and revealed landings, nine and ten following bytes, pausing and seeking, no page overflow, one frame visible, and SVG timing at three sampled instants. |
| `python3 factor.py` | The word plus nine further bytes leaves starts 13 and 14 unresolved for the landing. The search found `aab` as a counterexample to inferring the next byte from the word. |

The selected workspace checkout at `40353d87` predated the film. The separate source checkout used for the tests was `10320074ab71d075a789168dd266b3ea43e813d7`. The film describes 0.5.36 at `8915673701f3867c67e6155d46f53c3b4095dbf7`. The drafting record was read from `docs/film-social-drafting-record` at `cd9d5c51fcde14a1a34f096ae3f1b96729369d67`. Those references have different evidential roles.

The page test loads the HTML string into an isolated headless document. It initially reused a document between cuts and collided with the previous script's global bindings. Each page now has an independent context for its script. I also inspected rendered images of the plates and the reading. File output determinism is separate from browser rasterisation, font selection, playback timing or what a reader notices.

No release build, hardware benchmark, new theorem or reader trial was undertaken. The Rust harness tests the extracted classification functions. The Python model checks the illustrations. None of these observations certifies the complete production decoder.

## Research checkpoint · 28 December 2026

This branch preserves the original ten-commit study and its three prototype histories. The [README](README.md) gives the original refs and the commands to restore them. The [bundle](branches.bundle) has SHA-256 `c2425b2d947a85685c4ef7a731bbd35abfb1e551d9ea575916d2eff0b91d6855`.

Rebuilt both readings inside `research/intuition-interface/`. All 18 outputs matched the original lab archive byte for byte, including four whitespace-only lines in the HTML templates’ rendered output. [artifacts.sha256](artifacts.sha256) lists their reference digests. The 19 tests, the standalone Rust comparison against the source at the first parent, both Chromium viewport checks and the repository’s lightweight frontier check passed. The behaviour and evidence limits above still apply.

Scope ends at this branch checkpoint. No production dependency, release, benchmark or integration is part of the checkpoint.

## Wend transfer · 28 December 2026

The [runbook](wend_case/README.md) covers the new reading. The 19 first-return tests and 16 Wend tests passed together on Python 3.12.14. All 18 original render digests still match. [New reference digests](wend_case/artifacts.sha256) cover six generated projections, two records and the incremental branch bundle. The build test compares every generated file against the checked-in bytes in two subprocesses with different hash seeds.

* CPython 3.14.8 against Wend `b3bd497547e6e45abb168e8bdfe89232f958cd32` reproduced the 28 paired observations and the two follow-ups. Both analysis settings were run in each case. Returned equality examples were rendered again. These are observations of the public API, without a claim of completeness for arbitrary Python types.
* Both proof producers agreed with enumeration in all 26 two-slot contexts. The solver reports never serve as finite covers. The tests exercise stale anchors, unlicensed premise substitutions and personal text escaping.
* The named minima were cross-checked by excluding every subset one shorter. The 4,096-policy search includes the target. Counts of survivors therefore include the correct policy. The two unequal-value permissions per setting explain the independent lower bounds in §11.
* All 81 candidate writes obeying PutGet were enumerated. Each of the three obeying GetPut as well yielded a concrete PutPut failure. Both source controls passed all three laws and commutation on their declared four sources.
* SVG readback checked headers, dots and rings for 24 coloured cases. Chromium at 360 and 1080 pixels checked the four control states and both verdict modes, the paired intervention and return, and overflow with explanations hidden and expanded.
* Both bundles verified. The three new refs were fetched from the bundle and matched the merged branch tips. Exporting each tip separately gave 5, 5 and 6 passing Wend tests for A, B and C respectively. These include two shared grounding tests per tip. The repository’s lightweight frontier check passed after restoring the tracked premise files omitted by sparse checkout.

This is an isolated research checkpoint. No changes to Wend or the production crate, reader trials, performance runs or release tasks.
