# The access log format (`dstl 1`)

A *distillate* here is a recorded log of every memory access a piece of code made on one input,
in program order. The projectors in this crate read nothing else. They know nothing about the
code that produced a log, so any recorder that writes this format can be projected.

A log is one file: a short text header, then fixed-size binary records.

## Header

UTF-8 lines, each ending in `\n`, in this order:

```text
dstl 1
meta KEY VALUE...          zero or more; free text after the key
region ID NAME BASE BYTES  one per memory region
stage ID NAME              one per stage
records COUNT
end
```

- `ID` is a decimal integer below 256. Region and stage ids are separate namespaces.
- `NAME` contains no spaces.
- `BASE` is the region's first byte as hexadecimal with a `0x` prefix; `BYTES` is its size in
  decimal. Regions must not overlap. They are documentation and a check: every record's address
  range should fall inside one region, and a projector may report by region.
- Lines starting with `#` are comments and may appear anywhere before `end`.
- `COUNT` is the number of records after the header.

## Records

`COUNT` records of 16 bytes each, little-endian, immediately after the `end\n` line:

| Offset | Type | Field | Meaning |
|--:|---|---|---|
| 0 | u64 | `addr` | first byte accessed (a virtual address) |
| 8 | u32 | `dep` | index of an earlier **load** record whose loaded value this access's address was computed from; `0xFFFFFFFF` if none |
| 12 | u16 | `size` | bytes accessed, 1 to 65,535 |
| 14 | u8 | `kind` | 0 load, 1 store |
| 15 | u8 | `stage` | a stage id from the header |

Record indices count from 0. `dep` must be smaller than the record's own index and must name a
load. It is the *address* dependence only, the one that bounds memory-level parallelism: a load
whose address comes from an earlier load cannot issue until that load returns. A record names
at most one such load, the latest on its critical path. Data dependences of stored values are
not recorded.

A record that spans a cache-line boundary touches both lines; projectors split it.

## What a recorder must state

In `meta` lines: what code was recorded (with a commit), on what input, what was checked (for
example, that the recorded code's output is byte-exact against the original), and any modelling
choice behind addresses that are not the original program's (for example, a synthetic stack).

## Reading it

`projectors::log::Log::read(path)` (Rust) parses and validates a log. A text rendering, one
record a line, is `projectors text LOG`.
