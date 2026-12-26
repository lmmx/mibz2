# S, what is in the test builds

Control and trial are shadow trees of the base in [PROTOCOL](PROTOCOL.md).
Run `python3 $P/stage.py NEW-DIRECTORY base|s KIND`, where `$P` is this
directory. Each run verifies the input trees. The candidate delta is only
[s.patch](s.patch) and [sparse.rs](sparse.rs). No new or changed unsafe code.
`bare` has just that delta in S, nothing extra in the control. `public`
adds an example named `handoff` for valid and mutated input. `audit`
and `profile` are separate instruments, never for timing. Locked offline
release builds use the pinned compiler. The second layout adds
`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`.
Check [S-RULE](S-RULE.md) for the prior and gates.

## Counter conventions

`probes` is partition comparisons. `keys` is all reads of the endpoint
function, including probes. `baseline_keys` counts two logical endpoints
per tested band. These are algorithm counts, without assuming identical
load instructions or cache misses. Price partition comparisons as probes
and charge the survivors and 256 starts separately as in [PRICES](PRICES.md).
Also report a stress price charging **all** keys as probes on top of these
payments. Use reached blocks for the variable charges, matched ×4 actual
counts, 0.025 ms fixed and the original gross per reached full block.
For the reserve decision, isolate the inclusive cost of `sparse::recover`
if it is a distinct dynamic symbol. Compare to control minus the rest of
the candidate, using `Ir + 12 × Bcm` consistently. A nonpositive gross
does not support L. Keep layout disagreements visible.

## Initial harness checks, before the paired collection

Valgrind 3.24 sees the required ISA on this VM. Both writers are present
in the default binaries, and the default profiled writers have identical
opcode sequences across arms. A 28-byte input and one recompressed 800 kB
text block returned exact bytes and no counts at the ranks boundary.
`examples/cut` intentionally refuses the multi-stream ×1 as a source of
a single-stream prefix. The first whole ×1 stream instead exercised
`handoff_wire`, `wire_fwd_edges_plain_avx2` and `sparse::recover` in S.
These are harness checks, no relative measurement. Collection uses only
the predeclared inputs, including `cut` on the single-stream held-out file.
The first profile and audit builds predate formatting a call to one line
and adding the test-only module. Executable source tokens are the same.
The uninstrumented tree contains the final formatting and the unit test.

Next, compare both layouts' code and operation counts, the paired old
writer certificate, error triples and all output bytes. Keep elapsed
measurements off this machine.

## Local replay

Use an empty scratch directory `$S` and set `P` from the repository root.
Use Python 3.11 or newer, a Rust installation with 1.99.1, locked crates
already fetched, GNU objdump, Git, tar, Valgrind 3.24 and libc debuginfo.
The pre-existing files `corpora/wikidata.bz2` and
`corpora/wikidata-distinct.bz2` are from `bench/wikidata.py` and
`bench/wikidata_distinct.py` with their respective repository JSON pins
and archived chunks on `bench-data`. For the construction sequence see
`research/composition-probes/program-retained-ranks/i9/run.sh`.
The four-copy file is four bytewise concatenations of the first.
[The manifest](results-S/manifest.txt) pins the resulting files.

    P=research/composition-probes/direct-handoff-volume
    export RUSTUP_TOOLCHAIN=1.99.1
    unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    cargo build --release --offline --locked --example ab --example cut
    target/release/examples/ab gen "$S/guards" 16
    python3 -B "$P/inputs.py" references "$S/inputs" --guards "$S/guards"
    python3 -B "$P/inputs.py" mutations "$S/inputs"
    python3 -B "$P/inputs.py" manifest "$S/inputs" --guards "$S/guards"
    for step in stage build dis audit valid mutants count; do
        python3 -B "$P/local.py" "$S" "$step" || break
    done
    python3 -B "$P/library.py" "$S" --cpus 4
    python3 -B "$P/read_s.py" "$S"
    python3 -B "$P/archive.py" "$S" "$S/counters.tar.xz"

The count step also accepts `--debug DIRECTORY` for out-of-tree libc
debuginfo. Each phase is separable by layout and arm. The initial default
counts used the same Valgrind options directly from a shell. Binary and
disassembly digests can depend on build paths and debug lines. Compare
the actual instructions and routes. The [counter archive](results-S/counters.tar.xz)
contains the original eight traces, eight call graphs and four disassembly
extracts. SHA-256 is `b92e0e33227e12ac3ac640a25f7ac2dcb0e5a61f9bb877f0c35b758f7a4ac35c`.
The packer reopens the archive and checks every member. No reference or
candidate bytes are stored with the reports.

## Public and machine checks in progress, 04:15 UTC

All 34 valid calls per build (two arms, two layouts) agree. The four
mutation logs and their framed byte streams match, with 2,026 errors and
58 successful outputs in each. Raw case generator and outcomes remain
separate. No timings from this host.

The VM allows CPUs 0–4 and limits CPU time to four. The unrestricted
release suite in the default candidate reported 342 passes, seven ignored
and one failure. `parallel::plan_tests::the_policy_here` saw “5 cores of
4 CPUs” (`src/parallel.rs` line 7949). The same test also failed in JCC32.
The unchanged default binary passes that test under `taskset -c 0-3`.
[library.py](library.py) records the original policy result for all four
builds and runs each full suite plus the ignored ×4 program witness at
the consistent mask. The full gate is pending. A discrepancy in any
decoder result stops S.

The original staging used GNU patch. [stage.py](stage.py) now uses
`git apply --no-index`, available in the workstation image, and checks
the resulting Git object ID against that original staged `src/open.rs`.
An isolated nested checkout produced the same bytes. Both paths use the
same frozen overlay and input object IDs.
