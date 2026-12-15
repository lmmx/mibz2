claim: decoder-composition--python-lent-reader
by: codex
outcome: partial
evidence: research/composition-probes/python-lent-reader/ on build/python-lent-reader, predata plan 74aa63add, candidate 49ca892e1518848eedfecf8e2c7154c3321180c6, bench/cooperative/bench-python-lent-i9.json

**What was asked:** expose the current Rust in-memory reader to Python and deliver bytes with less copying.
**What changed:** two standalone abi3-py310 paths over the shipped reader. Blocks lends the validated Rust slice for one copy to an owned Python chunk. With a caller-supplied length, decompress_exact fills one Python-owned result directly and checks the final stream even on a size mismatch. No new unsafe code or product change.
**What I found:** the shipped reader already accepts PyBackedBytes. The block path avoids Python file callbacks and the whole-output handover. The known-size path also avoids a whole Rust result but pays for PyO3's zero-fill. Debug correctness and protocol tests pass, including a forced pool, retained chunks, cancellation, concatenation, malformed prefixes and late stream CRC. Physical performance is unknown.
**What's next:** verify the full input bytes and local panel. Independently review the exact head for the comparative development recipe. Obtain the separate queue-row grant, preserve release priority and score the returned final archive under PHYSICAL.md. A successful route needs its own production ownership and qualification.
**Caveats:** the VM cannot exercise the automatic 10-thread pool. Only one route has decoded length supplied by the caller.
**Incidents:** none
