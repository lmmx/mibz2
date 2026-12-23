claim: python-zero-extra-copy
by: claude-code
outcome: partial
evidence: docs/notebook/2026-12-15-python-uninit-bytes-handover.md (raw rows, harness, A/A rerun); corpora/wikidata.bz2 SHA-256 82f65ace; base 9609e3ae; 4-vCPU cloud VM, fresh process per call

**What changed:** Python's whole-output calls no longer hold the output twice. `mibz2.decompress()`, `mibz2.open(path).read()`, `BZ2Reader.read()` and `readall()` now hand their decoded `Vec` to an uninitialised `bytes`. The `bytes` is created with the stable-ABI `PyBytes_FromStringAndSize(NULL, n)` and filled from the back in 4 MiB steps with the GIL released, and the source shrinks behind each step. The abi3-py310 wheel and the Python API are unchanged. The work is in `src/python.rs` (`bytes_from_vec`, `move_back_first`), and whole reads now use `Reader.read_full`.

**Result (frozen rule in the claim, #3390): PASS.**
- **Peak RSS on Wikidata:** −44.7% at 1 thread and −36.2% at 4 for `decompress` (436 → 241 MiB, 468 → 299 MiB); −44.7% / −38.8% for `open().read()`; −44.7% / −39.5% for `BZ2Reader.read()`.
- **Wall and CPU:** within noise. One median above 1.02 (`BZ2Reader.read()`/1) did not reproduce in the rule's same-binary rerun: n = 15, median 0.991 against A/A 1.008.
- **Exactness:** 67/67 Python tests, with new tests at 13 MB, past the step.
- **Rust:** Miri, the unit test sweep and manual mutants on the helper.

**Next:** B5 independent adversarial review of the PR. Then merge, and carry it into the 0.5.28 release.

**Utility:** 3 | A user-visible memory cut of about 40% on Python's whole-output calls, with no packaging change.
**Incidents:** none
