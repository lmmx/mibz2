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
