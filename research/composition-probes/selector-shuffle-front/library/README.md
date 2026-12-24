`src/main.rs` links the shipped library (`base`) and the patched one (`cand`) into one binary and
times `scan` and `decode` in ABBA quads. To rebuild: a worktree at the base commit and one with
`../library.patch` applied, as path dependencies

    base = { package = "mibz2", path = "BASE" }
    cand = { package = "mibz2", path = "PATCHED" }

with BASE's `Cargo.toml` edited to a different `version` **and** `crate-type = ["rlib"]`. Without
the second edit both copies are written to the same `libmibz2.rlib` (a `cdylib` crate's file name
carries no hash) and the binary silently holds one of them twice: every ratio reads 1.000. Check
`nm whole | grep -c decode_runs_bmi2` prints 2. Run pinned: `taskset -c 1 whole SECONDS FILE...`.
