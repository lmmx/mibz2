# The i9 comparison for blocks that use all 256 byte values (#3992)

**Registered 24 December 2026, before any i9 data. Not queued.** The rule below was fixed in #4006;
this adds the two commits, now that 0.5.36 is released, and changes nothing else.

| role | commit |
|---|---|
| candidate | `aa62c9fd3147eebb93ee33692ecd689c028f7b67`: #3992 on the 0.5.36 release. Its `src/` is the code the B5 review passed at 27a820d6 |
| baseline | `8915673701f3867c67e6155d46f53c3b4095dbf7`: v0.5.36 |

The two differ only in `src/placed/contiguous.rs`, `src/rle.rs`, `src/runs.rs` and `src/runs/tests.rs`.
The plan is `bench/cooperative/bench-wide-symbol-front-i9.json`. It runs only at a pin where
`just validate-bench-wide-symbol-front-i9` passes, which checks both statements above.

## Question

#3992 changes `decode_parallel`'s default route, so merging it is its promotion. The owner accepts
binaries and source code as secondary targets for it, asks for this comparison first, and keeps the
Wikidata and `text` guards (`docs/journal/decisions.md`, 24 December 2026). On the i9, with one
decode a process: do binaries still gain, and does nothing guarded lose?

## Design

| | |
|---|---|
| arms | `child.sh`: `wide-whole`, the pin's `ab`, against `base-whole`, the `ab` of the plan's baseline |
| judged time | `api_s`, the `decode_parallel` call; `wall` adds reading the file and hashing the output, and is printed beside it |
| calls | **one decode a process.** Repeated calls in one process can be handed memory that is already mapped, and in unequal shares (#4004) |
| threads | 4, 10 and 20, unpinned |
| rounds | 16 paired, in 4 batches of 4, a warm-up round before each; at most 4,800 s |
| binaries | `wide-exe`: `cargo` of Rust 1.99.1, 36.1 MB. `wide-lib`: the first 36 MB of its `librustc_driver` |
| source | `wide-source`: the first 36 MB of this repository's Rust files at v0.5.35 |
| guards | Wikidata x4 and x1, `text`, `runs` |

`inputs.py` makes the binaries from the toolchain that `rust-toolchain.toml` pins and the source
from git, and refuses any bytes but the registered ones. #3992's own inputs were one VM's
`/usr/bin`, which nobody else can make again.

## Rule (`score.py`, tested by `test_score.py`)

Each cell is the geometric mean of the 16 paired ratios with a 95% t interval on their logarithms.

| corpus | required at 4, 10 and 20 threads |
|---|---|
| `wide-exe`, `wide-lib` | the whole interval below 1 |
| `wide-source` | not a loss: the interval is not wholly above 1. A gain is claimed only in cells wholly below 1 |
| Wikidata x4, Wikidata x1, `text` | not a loss |
| `runs` | a loss beyond noise of at most 5% (PERFORMANCE-POLICY §2, rule 3) |

- **PASS:** every cell meets its line. #3992 may merge, under the ordinary gates at its exact head.
- **PRIMARY LOSS:** only Wikidata or `text` cells miss. §2 allows one repeat of the same pin; the same cell losing again is a FAIL. With nine such cells and no real change, one in about five runs would show a loss by chance.
- **FAIL:** anything else. #3992 does not merge as it is.
- **INVALID:** an error, a missing round or a differing hash. No verdict.

The 5% on `runs` does not depend on a primary gain, and a `text` loss has no allowance here: the
allowances in §2 rule 2 need a Wikidata gain, which #3992 does not claim.

## What to expect

Binaries at 0.65 to 0.85. Everything else at 1.00, **Rust source included**. #3992 first reported
0.80 to 0.85 on source, but that input was a tar that also held compressed test fixtures, and the
two of its ten blocks that use all 256 byte values gave the gain. On the `.rs` files alone its
author reads 0.960 [0.935, 1.038] at 1 thread and 0.996 [0.957, 1.135] at 4, and has withdrawn the
claim (#3992 at 8f5dbc7f). The reviewer's VM (Xeon at 2.1 GHz), one decode a process, agrees:

| input | 1 thread, `decode` | 4 threads, `decode_parallel` |
|---|--:|--:|
| executables, 14 MB of `/usr/bin` | 0.661 [0.585, 0.754] | 0.743 [0.700, 0.757] |
| Rust source | 1.010 [0.984, 1.082] | 0.981 [0.952, 1.029] |

25 paired rounds at 1 thread and 41 at 4, #3992's `paired.py`, 27a820d6 against 9eaca3b5, on
10.6 MB of this repository's Rust files. The rule is unchanged: source must not lose.

**Trial of this harness** on the same VM, 5b6a33cc against its merge base b48edda3, through
`ab run` and `child.sh`: six rounds, a check that it works and not evidence. `wide-exe` read 0.67 at
4 threads and 0.83 at 10, `wide-lib` 0.71 and 0.78, `wide-source` 0.98 and 0.95; every hash agreed.
These same files through `paired.py`, 25 rounds at 4 threads: `wide-exe` 0.686 [0.665, 0.705],
`wide-source` 0.989 [0.953, 1.036].

## Before it runs

1. A review of this registration by an agent that wrote neither it nor #3992.
2. A queue row behind the 0.5.36 History runs, #3940 and #3923 (owner's priority, 24 December 2026).
