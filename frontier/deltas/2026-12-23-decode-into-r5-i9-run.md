claim: decode-into-r5-i9-queue
by: claude-code
outcome: done
evidence: decode-into-r5/run-20261223T145116Z; docs/journal/2026-12-23-decode-into-r5-readback.md; receipts/bench-decode-into-r5-i9/20261223T145042Z-130f39a871f7

# The run behind the `bench-decode-into-r5-i9` readback, and native tests since

Supplements 2026-12-23-decode-into-r5-i9-readback.md, which did not name the run. The verdict is unchanged: fallbacks NO LOSS.

`tests (macos-15)` has since run on #3899 (`4263bf0907`) and passed. CI runs no Rust tests on Windows, and nothing has been timed on macOS or Windows.

incidents: none
