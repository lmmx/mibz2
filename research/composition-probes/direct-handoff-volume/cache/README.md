# Replicating the two cache readings

From the repository root. `P=research/composition-probes/direct-handoff-volume`.
[Original rule](../CACHE-RULE.md), [supplementary rule](../MASK-RULE.md).
No need to rerun the profiler for the paper calculation.

## Replay

```sh
d=$(mktemp -d)
tar -xJf "$P/results-S/cache.tar.xz" -C "$d"
python3 -B "$P/cache/reconcile.py" "$d" --replay > "$d/check"
cmp "$P/results-S/cache.txt" "$d/check"
```

The archive includes all unmodified cost records, logs and receipts.
It contains the block certificates and per-block lane counts in both
builds. No corpus, executable, or measurement of elapsed time.
`--replay` checks these receipts against the pinned manifest and the
original assembly and block identifiers. It checks the strict predicates
directly on those fields. At capture, the script also ran the original
`account.record` on every observation with all inputs and executables
available. Both strict decisions must agree.

## Capture

After the [original S builds](../S-COUNTS.md), on fresh output paths
with the exact profiler binaries, block transcripts and reference
files, `S` the scratch root, Valgrind 3.24.0 on PATH. Add
`--debug "$your_debug_root"` if libc symbols use an alternate root.

```sh
d="$P/cache"
python3 -B "$d/collect.py" "$S"
python3 -B "$d/account.py" "$S"  # original check stops on the first disagreement
rustc --edition=2021 -O --test "$d/choice.rs" -o "$S/lane-boundaries"
"$S/lane-boundaries" --nocapture
python3 -B "$d/witness.py" "$S" stage
python3 -B "$d/witness.py" "$S" build
python3 -B "$d/witness.py" "$S" run
python3 -B "$d/mask_counts.py" "$S"
python3 -B "$d/reconcile.py" "$S"
python3 -B "$d/preserve.py" "$S" "$S/cache.tar.xz"
```

The observer reuses the resolution of narrow edge destinations and
the safe queue reader. It rebuilds each link from the encoded bytes
and compares the entire active slice. Each record in `FILE.lanes`,
in order of recovered blocks in `FILE`, holds the link count, band
count, fast callback count, three masked site invocation counts and
three counts of enabled dword stores. A second mask with no bits
set contributes an invocation and zero stores.

## Source identification

Debian `valgrind 1:3.24.0-3`, authenticated source package from the
[25 September snapshot](https://snapshot.debian.org/archive/debian/20260925T181338Z/pool/main/v/valgrind/).
Run `sha256sum -c` on the absolute path of [source.sha256](source.sha256)
from the unpacked patched source, with the three archives or descriptors
beside the tree. The following line numbers are for that version.

* `VEX/priv/guest_amd64_toIR.c` 29664–29668 and 28043–28070 implement
  `vpmaskmovd` stores as individually guarded dwords. The corresponding
  `callgrind/main.c` 1067–1075 routes them to `addEvent_D_guarded`.
  Compare 671–712 to the usual `flushEvents` at 386–410. There is no
  addition of the ordinary store event group in the guarded path.
* In `callgrind/sim.c` 1635–1642 the base instruction and full
  event sets differ. `events.c` 133–143 assigns each offset before
  skipping an absent group. `sim.c` 1254–1275 uses this instruction
  offset for one path and the independent full-state write offset
  for the other. The first does not have a separate write field
  for that masked operation. This predicts an exchange between
  groups in summed line costs, with the distinct write group intact
  in the full state. The exchange is tested against data. No reliance
  on which source line receives a particular charge.
* `callstack.c` 212 and 345 compute each inclusive edge using
  differences of full state. `dump.c` 1332–1374 prints `summary`
  using that state and `totals` using sums of dumped costs.
  The log prints the latter. The global and edge observations
  share a data source. The Rust witness is independent of both.

For the retained files, `graph` adds direct rows once per function
and treats the one row after each `calls=` as an edge. For each
relevant function, check self plus outgoing minus incoming.
All differences must be zero outside the active writer among
these functions. Its difference must equal the total discrepancy
in all 16 fields. Every field in the top inclusive edge must equal
the full-state summary before the original pricing functions can
see it. `drift` is summary minus the earlier branch run.
`attribution` is summed line totals minus summary. Nothing is
subtracted from or added to observed costs to make them match.

## Whole direct call

This observation changes only the collection boundary and destination.
The same binary still runs one direct worker and writes the entire
answer after return. `collect.py --scope consumer` selects
`*decode_direct_within`. The records in `consumer.txt` have column
headers. Each event vector
uses the same 16-field order. `drift` compares an inner edge with
its corresponding event vector from `cache.txt`. `scope` splits the
change in lower data misses. `capture` contains `edit` and `record`.
`record` contains `chase` and `record_other`. The disjoint parts are
`wire`, `plan_other`, `edit`, `chase`, `record_other`, `emit` and
`remainder`. `capture_ranks` and `capture_regular` give a second
partition of `capture` by entry edge.

To reproduce both the [consumer](../CONSUMER.md) and [growth](../REGROW.md)
readings offline, from the repository root

```sh
d=$(mktemp -d)
tar -xJf "$P/results-S/consumer.tar.xz" -C "$d"
tar -xJf "$P/volume/stock.tar.xz" -C "$d"
python3 -B "$P/cache/consumer.py" "$d" --replay | diff -u "$P/results-S/consumer.txt" -
python3 -B "$P/volume/regrow.py" "$d" | diff -u "$P/volume/regrow.txt" -
python3 -B "$P/cache/fill.py" "$d" | diff -u "$P/results-S/fill.txt" -
```

Capture commands, starting from the same scratch assets as above
and the [four stock audits](../volume/README.md)

```sh
python3 -B "$P/cache/collect.py" "$S" --scope consumer
python3 -B "$P/cache/consumer.py" "$S"
python3 -B "$P/cache/fill.py" "$S" --code
python3 -B "$P/cache/fill.py" "$S"
python3 -B "$P/cache/preserve.py" "$S" "$S/consumer.tar.xz" consumer
python3 -B "$P/cache/preserve.py" "$S" "$S/stock.tar.xz" stock
```

The capture-time `--code` check requires the original binaries and
exact [libc digest](../results-S/fill-code.txt). The stored graph
uses that library's guest-relative offset for the marker. A different
implementation may choose different fill instructions. The Rust Vec
extension path is inlined. The only call to memset in the disassembled
record function comes from that path, after testing length growth,
decrementing the extension and passing zero and the residual byte
count. The last byte gets its own store. The selected edge is the one
to that libc implementation from `core/src/ptr/mod.rs` 1963 inside
`Program::record`. Exclude reallocations and copies.
