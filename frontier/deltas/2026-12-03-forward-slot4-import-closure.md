claim: forward-slot4-i9-transfer-run
by: codex
outcome: partial
evidence: PR #2430; failed submit job 144154471670; bench/test_telemetry_check.py

Independent exact-head review found the prepared invocation unchanged, but submit
CI exposed a Class A root-import closure failure: the existing telemetry fixture
copies Justfile and .just without research/. Importing recipe.just from research/
therefore prevents unrelated existing recipes from parsing in that fixture.

Acquired independent integration after the u24 and A6a queue holders legitimately
released. Replaced only the new root import with the identical three-line recipe
invocation inline in owned Justfile. The prepared recipe file, driver, adapter,
registration and decision rules remain byte-identical; no fixture or gate changed.
The historical stop_test wording asks for a root import and is preserved. This
equivalent entry point fixes import resolution while executing the same frozen
run.sh with exactly the same arguments; it changes no scientific or queue gate.

All three telemetry and four root parsing tests pass after the correction, as do
local pc-ci and frontier checks. Renewed exact-head CI and independent review
remain required. Ordinary run ownership and one-attempt
physical evidence/readback gates remain required after integration.

Utility: 2 | fixes a concrete integration failure without altering the frozen screen.
