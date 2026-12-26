# Testing refusal after a worker has constructed the graph

[Question and forecasts](../RETRY-RULE.md), `ef03e45b7`.
This is a test harness for [S](../S-COUNTS.md) and the unchanged
writer. There is no dispatch, timer or change to a benchmark arm.

Use the scratch inputs and initial block logs from [the original
test](../S-HARNESS.md). Stage in fresh subdirectories of the same
scratch root with the repository toolchain and locked offline crates.

    d="$P/retry"
    python3 -B "$d/build.py" "$S" prepare
    python3 -B "$d/build.py" "$S" stage
    python3 -B "$d/build.py" "$S" build
    python3 -B "$d/build.py" "$S" run
    python3 -B "$d/check.py" "$S"

Files already written cannot be replaced. Build and run cells also
accept `--layouts`, `--arms` and (for run) `--names`. Raw per-block
traces stay local. No decoder consumes these files. For a single
arm and layout the ordinary plan, three forced failures and ordinary
retry all run on the same object, as do the blocks that follow.
The [observer](gate.rs) reads the real metadata activity flag and
publication length, verifies their values and returns whether to stop
the current builder. It never restores the flag, resets a length,
clears the scratch or provides data to the decoder. Injection points
are in [the staging script](build.py). A post-record refusal deliberately
tests a stronger failure than the normal success path requires.

The [driver](recovery.rs) poisons every destination byte with the
complement of the libbzip2 byte before each finish. It compares every
byte and block CRC, checks the whole chain, and invokes the independent
[scalar link and band oracle](../links_audit.rs) on every ranks graph.
[The reader](check.py) verifies coverage of all injection points
and reuses, hash checks the earlier block records, and requires the
same normal and forced results across roles and layouts. Only the
S-specific AA recovery and operation counts can vary by role.
A real page shortage is counted when only the page byte condition
fails at the ranks capture capacity check. An early rejection or a
forced stop cannot qualify. Printed trial indices are 0 original,
1 after wiring, 2 after recording, 3 after recording plus runs
builder veto, and 4 ordinary reuse.
