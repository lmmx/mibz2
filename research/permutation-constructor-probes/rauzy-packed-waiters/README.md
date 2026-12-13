# Packed FIFO waiters for the g2 Rauzy scheduler

**Storage PASS; no established timing win.** This executable primitive replaces
#2898's `Vec<Vec<u32>>` waiter table with two u32 row directories and one
recycled node arena. It preserves the entire g2 issue trace on 18,030 exhaustive
columns at each of four widths and on 38 existing corpus blocks. It is a
scheduler storage improvement, not a labelled constructor or byte emitter.

## Exact operation

Input: row count and a sequence of `add(row, value)`, `detach(row)`, `pop(drain)`
and `finish(drain)` operations, with additions allowed while a detached list is
being consumed. Every detached list must be exhausted before `finish` (as the
scheduler does). Row indices must be in range. Output: the same FIFO values as the dense table, including
repeated values. Rows are independent. A detached list contains exactly the
values present at detachment; later additions belong to a new list. All code
is safe Rust, and the compiled probe forbids unsafe code.

Packed storage uses `heads[row]`, `tails[row]` and 8-byte `(value,next)` nodes.
Detachment clears both directory entries and returns the old head. Popping
saves the next index before putting the old node on the free list. Therefore
reentrant enqueue may reuse the popped node without changing any remaining
old link. Invariant: row lists, detached lists and the free list are disjoint;
every node is in exactly one. FIFO appends and detach/pop preserve this by
moving one node/list between these sets. This is a code-level argument, not
a machine-checked proof.

The packed table uses `8(n+1) + 8*node_capacity` bytes. Dense storage uses
`24(n+1) + 4*sum(list_capacity)` on this 64-bit target, including a detached
list until its iterator is dropped. The probe tracks peak allocation capacities,
including capacity growth, not only live elements. Allocator headers, transient
allocator reallocation internals, stack fields, RSS, and the unchanged geometry,
heaps, free stacks and traces are excluded. Both timed arms include their peak
bookkeeping. Retained arena capacity can lose to dense storage on other inputs;
this is not a universal memory bound improvement.

## Matched result

Frozen rule: [FROZEN.md](FROZEN.md), commit `3f2f2060b`; measured code:
`ff0cad08e`. Reference source is preserved verbatim at [reference.rs](reference.rs)
from `cf4f1e83b840c42bca090fcd63150dde575bfc9b` (#2898).
[scheduler.rs](scheduler.rs) retains its geometry, ready queues, selection and
step ordering; only the waiter interface and trace/peak reporting are adapted.
The generic interface compiles to separate dense and packed implementations.

| fixture | blocks | rows | maximum packed/dense waiter bytes per block | median time ratio | control spread | timing verdict |
|---|---:|---:|---:|---:|---:|---|
| text | 15 | 13,270,548 | 0.4861 | 0.8239 | 1.3235 | INVALID |
| runs | 1 | 254,432 | 0.4017 | 0.8772 | 1.5214 | INVALID |
| pattern | 22 | 19,600,000 | 0.3334 | 0.9608 | 1.0695 | no 5% win |

Maximum waiter capacity across text blocks: dense 23,568,464 bytes,
packed 11,394,192 bytes. Storage is strictly lower on **every** fixture block.
Invalid timing medians are shown for audit only and support no speed claim.
No repeated screen was run. This hosted AMD EPYC experiment is not i9 evidence.
The primary Wikidata corpus was not used and no production admission is implied.

The operation preserves `(row,A,B,tick,free)` trace, terminal geometry summary,
step count, paid count, tick count and idle count. Exhaustive tests include all
binary columns of lengths 1..12 (8,190), all ternary columns of lengths 1..8
(9,840), and empty input, at lanes 1/4/8/16. Constant and multicycle columns
are included. The original single-cycle completion theorem is not asserted
for multicycle inputs. Direct tests cover duplicates, empty rows, independent
rows, detached-list reentrant enqueue, node reuse and repeated drain/refill.
Existing compressed fixtures provide 38 further g2/8 trace comparisons.

## Reproduce

From the repository root, with its pinned Rust toolchain:

```sh
P=research/permutation-constructor-probes/rauzy-packed-waiters
cargo build --release --locked --manifest-path "$P/Cargo.toml"
"$P/target/release/rauzy-packed-waiters" check
F=research/composition-probes/forward-slot4-parity-rescue-i9/corpora
taskset -c 2 "$P/target/release/rauzy-packed-waiters" bench "$F/text.bz2" "$F/runs.bz2" "$F/pattern.bz2"
python3 "$P/summarise.py"
```

The last command reads the preserved screen; it does not run a new experiment.
CPU 2 must be in the host's allowed affinity set. Raw repeats, environment,
fixture/binary hashes, exactness output and summary are in [data](data/).
The timer includes scheduler allocation, initialisation, all step selection,
execution and destruction, but excludes Scanner/MTF, run extraction, trace
checking and compressed input. There is no byte-emission stage to charge:
full constructor C+E and byte exactness remain for the labelled constructor.

## Composition boundary

`waiters.rs` is a drop-in storage primitive for the preserved scheduler's
`note`/`after` interface. It can be composed with the separately held
`rauzy-g2-labelled-constructor` if that constructor retains this FIFO wake
semantics. Such composition needs its own exact byte and paid-cost checks;
this work changes none of that holder's files or questions. The sparse
endpoint-index investigation is also separate. No queue, production source,
root dependencies, atlas price or prior verdict was changed.
