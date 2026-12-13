# Open on the six admitted columns

[open.csv](open.csv) prices an isolated invocation of the Rust Open kernel on each block. All six outputs match the backwards LF oracle byte by byte, before RLE1. The harness exposes the existing module and appends two measurement boundaries in a temporary copy. It changes no decoder methods. It uses LIMIT 16, 16 rank-sampled anchors, four active lanes and the shipped in-place stitch.

## Reproduce

From the repository root, point `columns` at the admitted manifest and the six `block-*.L` files. Use the pinned Rust toolchain and Valgrind with Callgrind and Massif. These runs used rustc 1.99.1, default features, release, fat LTO, one codegen unit, no CPU tuning and Valgrind 3.24 on x86-64 Linux. The [pinned walk journal](../../../2026-12-08-exchange/2026-12-10-pinned-forecast-chatgpt.md) includes the local runtime setup.

```sh
d=docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/open
columns=/path/to/admitted-bwt
work="$(mktemp -d)/open"
python3 "$d/measure.py" "$columns" "$work" > "$work.csv"
python3 "$d/measure.py" "$columns" "$work" --read > "$work.reduced.csv"
cmp "$work.csv" "$work.reduced.csv"
```

The script verifies all input hashes, writes capped records and the Rust outputs `$work/block-*.raw`, and checks the output after every profile. Rust's input is the run list supplied by a real injective front end, represented as u16 values with the byte in the high eight bits and a width of 1 to 127 in the low eight bits. The Python script constructs this representation from L outside the profile. The oracle checks that each of these six marked inputs is one cycle.

## Measurement boundary

The [driver](driver.rs) runs a fresh kernel and output allocation per process, with the [measurement functions](harness.rs) appended only in the work tree. Separate invocations of Callgrind use `--cache-sim=yes --D1=32768,8,64 --LL=262144,4,64` and one of `--toggle-collect=*price_open_build*` or `--toggle-collect=*price_open_walk*`. Each includes all callees. Construction precedes the walk in both processes. The sample excludes file I/O, generation of input records, the validation replay and the downstream RLE1/CRC. It includes the following work.

* Build pays for admission, record validation, the first pass, output allocation, elimination, dictionary construction and wiring. On these builds the inclusive arcs to `construct_first_slot8`, `induced_with` and `wire_fwd_edges` are distinct. The CSV reports those costs separately and collects the balance in `build_other_Ir`.
* Walk pays for tag setup and restoration, the entire lane walk including steady, drain and spill paths, slab allocation and copies, and stitching.
* Ir counts guest instructions. Dr and Dw count all data reads and writes, including stack accesses and copies. DLmr and DLmw count simulated read and write misses in the 256 KiB level across all those accesses. Code placement, allocation layout, paths and libraries can move these counts. The wrapper and fresh allocation also differ from a worker reusing buffers between blocks. There are no hardware timings.

Massif uses `--time-unit=B --peak-inaccuracy=0.0 --max-snapshots=500`. `peak_heap` is peak requested heap bytes for the Rust process. `peak_work_bytes` subtracts live heap immediately before the first n+16 output allocation, after the duplicate input bytes were freed. This includes output, scratch, dictionary and lane storage. `peak_work_with_records` adds back the live u16 input. These figures exclude stacks, allocator overhead and the separate Python oracle. Peak memory across six serial runs is the maximum, not their sum. The reducer checks for the allocation sequence, so a different allocator may require inspecting the Massif snapshots.

## Address count and price

An unprofiled replay uses the restored Rust edge entries and actual code lengths. It counts source-level table references. Each emitting edge gives a lens lookup and either an inline slot or a long descriptor. A long word adds one addressed spelling range of the recorded byte length. When a long word in the main loop fails its fit check, the spill path obtains its descriptor again. The compiler can reuse some values. A length and a slot can issue in parallel once their shared code is available.

`edge_reads` includes 895,391 emitting reads, 344 issued reads in aborted batches or final checks, and 440 hit probes. The latter two sum per block to the four-lane control count in [lane_scale.csv](../../open_walk_skip/lane_scale.csv), where block numbers are one-based. The 16 anchor launches per block have known addresses. `tag_rmw` also counts the 16 tag sets and 16 restorations per block. Across six blocks the accounting is

| Source-level events | Count |
|---|---:|
| Edge reads, excluding tag modifications | 896,175 |
| Tag read-modify-writes | 192 |
| Length lookups | 895,391 |
| Slot lookups, including 939 spill rechecks | 896,330 |
| Long spelling ranges (4,066,170 bytes) | 53,630 |
| Gross logical reads | 2,741,718 |
| Data-dependent addresses after removing tag modifications and 96 launches | 2,741,430 |

The last line counts table probes and range starts whose addresses depend on loaded values. It is neither a count of serialized waits nor a count of individual machine loads in a range. Use Dr for the latter together with all other reads, and DLmr for simulated misses. The four lanes can overlap requests.

| Phase | Ir | Dr | Dw | DLmr | DLmw |
|---|---:|---:|---:|---:|---:|
| Build | 49,416,007 | 7,761,994 | 14,617,479 | 76,009 | 274,195 |
| Walk and stitch | 29,503,230 | 10,507,666 | 3,698,316 | 610,418 | 95,051 |

Maximum live work was 1,932,801 bytes including output, or 2,199,267 bytes with the capped input records.
