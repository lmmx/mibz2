# primary-index-transport-property: record

Investigation `decoder-composition--primary-index-transport-property`, derived-BWT campaign lead 8.
Protocol frozen first in [PROTOCOL.md](PROTOCOL.md) (commit on this branch before any code ran).
Verdict: **PASS**. A derived decoder given only the derived column at a context, its word
dictionary, the transported primary `(π_W, δ_W)`, `n`, the block CRC and (when `origPtr`'s
cycle misses the section) one self-return exception reproduces libbzip2 1.0.8 exactly: the same
bytes, or an error exactly when libbzip2 errors, on every block of all five suites.

## What is here

- `src/lib.rs`: the gate. `DerivedWalk` is the interface a derived decoder implements;
  `DerivedBlock` is everything it may see; `check_block` crafts a stream for a column and
  `origPtr` (the root test suite's block writer, copied), decodes it with libbzip2 and compares
  the derived result at every given context. `Reference` is the plain derived decoder. `derive`
  is the test-side producer: from the column alone it builds the section by backward search
  (checked by brute force), each row's incoming return word, the dictionary ordered by `r·w`,
  and the transport, and it asserts Theorem 1 (derived stable LF equals first return of LF) on
  every block.
- `src/main.rs`: the five frozen suites, plus four deliberately wrong decoders that the gate
  must reject. `cargo run --release` runs everything in about 10 s on 4 vCPUs; arguments
  `1`..`5` and `mutants` select suites.
- `data/run-output.txt`: the run recorded below. `findings.tsv`, `SHA256SUMS`.

Environment: rustc 1.99.1, 4 vCPU cloud container, `origin/master` 617ee6b2df, `bzip2` crate
0.4 (static libbzip2 1.0.8).

## Results

| suite | blocks | derived decodes | libbzip2 ok / err | Inside | OutsideMeeting | OutsideDisjoint | mismatches |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 exhaustive columns (`ab` ≤ 10, `abc` ≤ 7, every `origPtr`, every context ≤ 3) | 39,758 | 496,166 | 37,754 / 2,004 | 119,274 | 222,494 | 154,398 | 0 |
| 2 malformed headers (`origPtr` = n, n + 7; CRC bit flipped) | 9,093 | 77,275 | 0 / 9,093 | 19,971 | 31,816 | 25,488 | 0 |
| 3 random wide columns (n ≤ 4096, 2..256 symbols) | 2,000 | 191,725 | 1,983 / 17 | 14,127 | 148,402 | 29,196 | 0 |
| 4 real encoder (13,742 `ab` blocks ≤ 14 + 12 text/periodic blocks ≤ 64 KiB) | 13,754 | 172,700 | 13,754 / 0 | 41,281 | 131,419 | 0 | 0 |
| 5 multi-block streams (2..5 blocks) | 50 | 185 | 43 / 7 | 71 | 77 | 37 | 0 |
| **total** | **64,655** | **938,051** | 53,534 / 11,121 | 194,724 | 534,208 | 209,119 | **0** |

- 25,958 of the blocks are walks that stop partway through a lap (`n` not a multiple of
  `origPtr`'s cycle length); every one matched.
- libbzip2's errors in suites 1, 3 and 5 are blocks whose walk ends inside an RLE1 run; the
  derived side refused each of them, and every CRC and `origPtr` error in suite 2.
- **Real encoder.** In all 13,754 blocks the sorted-rotation column, written with the crafted
  writer, decodes under libbzip2 to the input, and the row the encoder's `origPtr` names equals
  rotation 0. The copy chosen in periodic blocks, as (copy index, copies): `(1,2)` 120,
  `(0,2)` 22, `(2,3)` 18, `(3,4)` 8, two each of `(0,3)`, `(1,3)`, `(4,5)`, `(5,6)`,
  `(6,7)`, and the last copy in each of the three periodic text blocks (`(57,58)`,
  `(562,563)`, `(659,660)`). The 13,742 small-block counts reproduce §6 of the theory note
  exactly. The transport needs no tie rule and the gate assumes none.
- OutsideDisjoint never occurred on a real-encoder block, as the theorem requires.
- The shipped decoder (`mibz2::decode`) agreed with libbzip2 on every crafted stream (bytes or
  error), including all malformed columns. That is a cross-check, not this verdict.

## The gate is sensitive

Each mutant is the reference with one plausible mistake; run on every column over `abc` up to
length 6, every `origPtr`, every context up to length 2:

| mutant | mistake | blocks rejected |
|---|---|---:|
| reference | none | 0 |
| `ignore_delta` | starts output at the derived row, not `δ` bytes in | 4,344 |
| `ignore_exception` | walks the section when `origPtr`'s cycle misses it | 4,140 |
| `unstable_ties` | reverses the order of rows sharing a word code | 1,566 |
| `whole_laps` | assumes the walk closes after whole derived laps | 2,052 |

## What this settles and what it does not

- Theorem 4's three-case primary rule is now an executable property against the libbzip2
  oracle rather than against the theory note's own Python walk, for arbitrary columns
  (malformed and multi-cycle included), arbitrary `origPtr`, real encoder output and
  multi-block streams. Theorem 1 was re-asserted on all 938,051 derived blocks.
- It is a correctness gate, not a constructor or a speed result. It says nothing about
  building the derived column cheaply (the campaign's binding gap).
- `derive` builds the section by checked backward search and walks; a production producer would
  differ, and must itself be put through `check_block` by supplying its own `DerivedBlock`s.
  The gate deliberately keeps the producer and the decoder separable for that reason.
- Error kinds are not compared: libbzip2 reports one data-error code.

## Next action

When any derived path is proposed for `src/`, promote `src/lib.rs`'s gate into the root
`tests/` (a root edit under ordinary acquisition) and implement `DerivedWalk` (and, if the path
ships its own producer, a producer hook) for it. Until then this crate is the gate; run it with
`cargo run --release` from this directory.
