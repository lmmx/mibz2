# Initialize only the completed prefix of the owned output

Investigation `decoder-composition--whole-spare-prefix` on 15 December 2026.
This is an unvalidated research overlay. The reviewed pin and finite budget of
[#3430](https://github.com/lmmx/mibz2/pull/3430) remain unchanged.
There is no workstation request, default change or adoption authority here.

The question is whether the bounded planner can keep its pressure recovery
and let workers fault and fill each destination once. The baseline is the
[linear reference](https://github.com/lmmx/mibz2/blob/39bc105bb927e1b77f5f3afe54dcfa71df0b08bb/src/placed/contiguous.rs).
It uses a fallible reservation and then extends the vector by writing zeros
on the caller before allowing workers to write the very same pages. The
released decoder already avoids this initialization pass in its separate
copier stage. It materializes each decoded block before copying it again.

## How much work the reference requests

`schedule.py` applies the immutable reference's 32 MiB growth rule to the
existing Rust [block census](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/research/composition-probes/pool-output-writeback-bounds/blocks_x4.tsv).
An independent reconstruction of all twelve Wikidata windows reproduced the
registered SHA-256 of both compressed inputs. Decoding each block and checking
its CRC and each stream CRC produced the same lengths and symbol counts at
all 1,724 positions in the repeated input.

| Input | Epochs | Output bytes | Reference cumulative zero initialization |
|---|---:|---:|---:|
| Wikidata ×1 | 7 | 209,700,196 | 233,354,628 |
| Wikidata ×4 | 26 | 838,800,784 | 866,055,216 |

These are logical byte counts. Allocator behavior, kernel page clearing,
memory-controller traffic and throughput require separate observations.
Worker startups, speculative planning, RLE1 discovery, the temporary
inverted bytes, cursor management, chain validation, CRCs, reallocations
and the final shrink all remain paid. No decoded length is supplied.

## Boundaries and safety argument

The only new unsafe operations live in `spare.rs`. The original
`#![forbid(unsafe_code)]` on the placement code remains in force.

1. A reservation may fail without any write. The writer gets exactly a
   checked prefix of the spare capacity starting at the old vector length.
   Its closure is higher ranked over that borrow. The caller cannot retain
   a slice in the result or resize the vector while a piece is live.
2. A single private fresh tail can only lose bytes from its beginning by
   `split_at_mut`. Carved lengths cannot exceed the original slice in total.
   Each piece has a private storage value and cursor. Existing caller-owned
   storage carries no credit toward the fresh allocation.
3. Copy and fill advance the cursor only after every newly covered byte has
   been written. A CRC view checks its upper bound against that cursor and
   its range against the same allocation. Every initialized byte is a valid
   u8, with the same alignment and size. The view borrows the piece.
4. Completion consumes a full piece exactly once. A dropped, forgotten or
   partially written piece of positive length leaves a deficit. Outstanding
   pieces can complete in any order. Both sums are at most the spare slice's
   length, even with empty pieces. No integer wrap can erase a deficit.
5. All scoped workers join before the callback returns. The enclosing
   function regains exclusive access to both counters and the vector.
   Relaxed increments record amounts only. The scope joins synchronize
   writes. A short count, error or panic leaves the old length unchanged.
   Equality proves the entire contiguous carved prefix initialized, so
   `set_len` may include exactly those bytes. An unused suffix stays spare.
6. The next epoch keeps pending plans without any old destinations. A
   later refusal drops the private vector before the unchanged public
   fallback. All ordinary checks, including the 64 MiB item limit, level,
   block CRC, stream CRC and exact candidate chain still apply.

## Reproduction and gates

From a clone with the linear reference available, stage in a disposable
directory. The script checks the source hashes and applies only the
consumer adaptation and new module in that directory.

```sh
# d and tmp are set by the archive's top-level recovery instructions.
python3 "$d/spare/schedule.py"
python3 "$d/spare/stage.py" "$tmp/reference" --reference
python3 "$d/spare/stage.py" "$tmp/variant"
(cd "$tmp/variant" && cargo test --release --locked --features pooled-division --lib pooled)
(cd "$tmp/variant" && cargo +nightly miri test --features pooled-division --lib pooled_spare)
```

The writer tests cover mixed copy and fill, incomplete pieces, out-of-order
completion, unwinding, guard ranges and seeded differential checks across
successive epochs. The original slice, ring, cancellation, corruption,
reallocation and refusal tests remain applicable. Before any hardware
request, run the reference's whole-file, 680 MiB pressure and overlong-item
checks, explicit fuzz and mutation tests, Miri and independent adversarial
review. Local checks alone cannot qualify a production change.
Any physical follow-up requires separate authority and must charge the
whole `decode_parallel` call on the actual ×4 workload.
