# Absorbing first-hit bands: investigation record

Question and finite budget frozen at `79a32138` before implementation/data.
Source baseline `cb6fc017f0441e3878387bc6c75c908c36661396`.

## Attempt 1: uniform-depth active composition

The operation keeps a completed first band unchanged. It intersects only the
images of active first bands with the second source partition, appending the
second word and copying its done bit. Active images are disjoint because an
unfinished horizon-t walk has exactly destination p^t(x). Completed images
need not be disjoint; validating the entire image as a permutation would reject
legitimate first-hit maps. The implementation validates only active injectivity.

No defect or counterexample in the registered checker. One attempted launcher
command used unavailable `/usr/bin/time` and executed no checker; the actual
run used Python resource limits and `signal.alarm(180)` instead. First actual
run: 9.782 user + 0.044 system CPU seconds, 9.846 seconds elapsed, 11,776 KiB
maximum RSS. These are finite-budget observations, not a comparative benchmark.

`data/finite.json` is deterministic. `python3 check.py` regenerates it.
The registered binary, distinct-word, seeded, cycle and invalid-input checks
all passed. The checker uses row enumeration only in fixture creation and its
independent oracle; composition and anchor extraction use intervals and DAG IDs.

The generic variable-depth guard has three active image intervals all equal to
[0,3), so three cuts must be applied repeatedly. Its nine pieces exceed the
six-record additive bound. This is a counterexample for arbitrary active maps,
not for uniform powers of one permutation, which the theorem covers. The first
map is a variable power of a rotation with empty labels; the second independently
labelled identity map is a separate operation. No claim that both are horizons
of the same labelled permutation is made.

## Scope and disposition

Proved operation plus finite falsifier, not a priced representation or decoder
speedup. This supplies an exact early-stop composition primitive missing from
the earlier full/sparse composition receipts. It does not discover useful
anchors, avoid intermediate fragmentation, certify an arbitrary mixed-depth
schedule, or establish cheaper construction on a corpus. No new production,
queue, catalogue or implementation obligation is created.
