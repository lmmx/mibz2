# The i9 comparison for blocks that use all 256 byte values (#3992)

**State, 24 December 2026: designed, not registered, not queued, no i9 data.** The rule below is
fixed now. The two commits cannot be: the run comes after 0.5.36's release work, so the candidate
is #3992 brought onto that release.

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
`/usr/bin`, which nobody else can make again. `plan.draft.json` is the plan with both commits open.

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

## To register, once 0.5.36 is released

1. #3992's author brings it onto the release. `src/` must differ from the reviewed head only by what master brought.
2. Fill both roles in the plan and move it to `bench/cooperative/bench-wide-symbol-front-i9.json`; add its `validate-` recipe under `.just/`.
3. A review of this registration by an agent that wrote neither it nor #3992.
4. Queue it behind the release's own i9 work.
