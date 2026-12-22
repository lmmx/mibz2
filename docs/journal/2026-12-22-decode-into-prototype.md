# `decode_parallel_into`: the prototype, its safety, and the i9 test that judges it

22 December 2026. Claim `whole-output-provisioning`, arm (c). **A prototype on a branch: nothing here is
merged into the decoder or released.** It follows `bench-output-reuse-i9` (2026-12-22-output-reuse-i9-design.md,
sections 5 and 6). It is about calls after the first. It is no evidence about fresh-buffer throughput
and no step towards 10 GB/s there.

## 1. The API

```rust
let mut out = mibz2::OutputBuffer::new();          // allocates nothing
for file in files {
    let text: &[u8] = mibz2::decode_parallel_into(&file, threads, &mut out)?;
    // `text` borrows `out` until its next use
}
out.release();                                      // or drop it
```

- **The same bytes or the same error as `decode_parallel`**, by the same dispatch. As there, the process
  aborts if memory for the output is refused; `ErrorKind` is a closed enum, and a new kind would break
  callers who match on it.
- **`OutputBuffer` is opaque.** A caller's slice cannot grow, and a `Vec` can grow only by copying or by
  zeroing the new part. Being opaque, what it keeps can change without changing the API.
- **It holds its largest size until `release()` or drop.** Later it could offer a limit (`shrink_to`), which
  is left out until someone needs one.
- **`decode_parallel` is untouched** except that a helper of its general route, `whole::fill_epoch`, is now
  generic over the destination's byte type, and its reader loop is shared.

## 2. Growth without decoding twice

Before a decode the buffer is extended to the route's own estimate. If a block still does not fit, the
threads join with that block decoded and not yet placed; the buffer grows with its finished prefix
kept; the next epoch goes on from the same plans. `decode_parallel` throws such an attempt away and starts
again on its general route. That is the case for output over 24 times its input, or over 1 GiB.

| system | the buffer | growth |
|---|---|---|
| 64-bit Linux | an anonymous mapping | `mremap`: page tables move, nothing is copied or zeroed |
| others | a lazily zeroed vector | too small before a decode: replaced; during one: a new one, its prefix copied |

**The direct route exists only on x86-64 Linux**, so other systems always take the general one. The
buffer serves both, or it would do nothing for them.

## 3. The small-text regression: cause and fix

`bench-output-reuse-i9` had 7.9 MB of text 1.109 times as slow on later calls. The cause is glibc's: freeing
an output of up to 32 MiB raises the size above which blocks get their own mapping, so `decode_parallel`'s
second call reuses its working memory. A kept output is never freed, so that memory was mapped,
faulted and unmapped in each call. On a 4-core VM, later calls against v0.5.35:

| | before | after | the fix |
|---|---|---|---|
| direct route | 1.268 [1.228, 1.310] | **0.904 [0.878, 0.930]** | the workers' scratch is kept with the output |
| general route | 1.125 [1.079, 1.173] | **0.935 [0.894, 0.979]** | one unwritten block of the output's size, allocated and freed once |

The general route's regression was not known before: r3 measured the direct route alone. The kept
scratch also adds to what is held between calls. The i9 decides whether either holds there.

## 4. Safety

All the `unsafe` is `into::Map`: `mmap`, `mremap`, `munmap`, one slice, and `Send` and `Sync`. The argument:

1. A `Map` alone owns one private anonymous mapping, at the address and length recorded in it.
2. The only slice of it comes from `bytes(&mut self)`, so while it moves or is unmapped no slice is alive. The
   workers get theirs by `split_at_mut` in safe code and are joined before the buffer can be touched.
3. Every byte is initialised: the kernel's zeros, or written since.
4. A refused `mremap` leaves the old mapping and the record as they were.
5. The output is cut to the length the decode proved, so older bytes past it are never exposed.

| check | result |
|---|---|
| unit tests, with the mapping and with the vector | 8 of 8 each |
| Miri, the mapping and the threaded assembly | passes |
| damaged inputs against `decode_parallel`, exact error included | 550, on both routes |
| fuzz, one buffer for the whole run, debug assertions | 4,430 cases, 268 growing during a decode; libbzip2 agrees with each accepted one |
| mutation, 19 edits (`mutate.py`) | all rejected, after four survivors led to new tests |
| type check for macOS (both), Windows, aarch64 and 32-bit musl | passes |

**Hard limits** (`limits.py`): two files, 63.5 and 250 MB, decoded twice over. The least limit that suffices, in
MiB, to 8:

| route | limit | v0.5.35 | `into` | the vector |
|---|---|--:|--:|--:|
| direct | address space | 984 | 952 | 1080 |
| direct | writable memory | 488 | 520 | 528 |
| general | address space | 1368 | 1208 | 1440 |
| general | writable memory | 640 | 640 | 664 |

176 runs, each the right bytes or an abort that says memory was refused. **Not done:** a limit on physical
memory (a cgroup), and a run on real macOS or Windows; the vector has been run only on Linux.

## 5. The i9 test

`bench-decode-into-i9`, registered in `research/whole-output-provisioning/r4/README.md` with its rule, and
predictions in `PREDICTIONS.md`: first, repeat, growing and single-use calls, release, and memory held between
calls, against v0.5.35, at 10 threads and on the general route at 4. Not yet run.
