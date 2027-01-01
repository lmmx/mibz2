claim: decoder-composition--exact-capacity-read
by: claude-code
outcome: done
evidence: src/rle.rs; tests/read_api.rs (exact_capacity_is_never_reallocated); prior finding: research/byte-run-lifetime 82fe6e7a54, research/composition-probes/byte-run-lifetime/{TAIL.md,results/tail-reader.txt}

**What was asked:** take the capacity-doubling abort out of the stopped A2 investigation (docs/journal/2027-01-01-performance-research/readback-2027-01-01.md) as a reliability fix, whatever its speed verdict.
**What I found:** the fault is in released 0.5.42, and is wider than A2 recorded. `BzReader::new(..).read_to_end` into a `Vec` with capacity for exactly the decoded bytes doubled it on ordinary text as well as on A2's constructed tail. There are two causes. The RLE1 kernels ask for `n + 64` spare bytes for a block of `n` inverted bytes, which the last block of such a buffer seldom has. The scalar tail then asks for the input it has left, which can be longer than its output. Under a 64 MiB address-space limit both inputs (33.6 MB decoded) aborted on `v0.5.42`; `decode` survives one of them and not the other, since it grows a buffer of its own.
**What changed:** `rle::unrle` works out a block's decoded length when the spare room is below `n + 64` but could still hold the output, and if it fits writes it in place with safe code. `unrle_scalar` reserves only when its output needs it. No unsafe code changed (one comment inside a kernel did). Both inputs now pass under 64 MiB, and the buffer keeps its address and capacity. The new reader test fails on the old source.
**Cost:** fresh `decode` of four text members executes the same instructions as 0.5.42 (143,006,538 against 143,006,249). An input whose output buffer grows many times pays for one extra run scan at a growth: +1.2% instructions on A2's constructed input, four members. Exact-size reads of text: +0.07%.
**What's next:** nothing open here. The held deferred expansion of #4244 (6c064c53e9) reaches the kernels without passing `unrle`; if it returns, this check must stand in front of that path too.
**Caveats:** instruction counts and limits are from a VM, with no timing claim. A buffer that is really too small still grows by doubling, as any `Vec` does, and allocation failure still aborts. A2's STOP and its record are unchanged.
**Incidents:** none
