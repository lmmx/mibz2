# The i9 comparison for blocks that use all 256 byte values (#3992)

**Registered 24 December 2026, before any i9 data.** The first rule was fixed in #4006. An independent
review of the registration (#3992, review 6496009320) then asked for four changes, made here, still
before any i9 data: the last section lists them. The baseline was then v0.5.36. #4028 has since changed
the streaming reader (`src/parallel.rs`) on master, so both commits moved onto it, again before any i9
data. Last, CI began to refuse a validation whose git commands could read the whole tree (#4023), so
`inputs.py` now archives v0.5.35 whole and picks its `.rs` files itself, and the recipe compares the
frozen paths by name. The candidate moved to the commit with that change; its source, the made inputs'
digests and the rest of the registration are the same.

| role | commit |
|---|---|
| candidate | `0d75dda100850ba381e1632c67f10287967ed0f1`: #3992 on that master. Its four files are the code the B5 review passed at 27a820d6 |
| baseline | `fbc959009975b558292b758d7c287ce168fe9512`: master after #4028, the 0.5.37 candidate |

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
| rounds | 16 paired, in 4 batches of 4, a warm-up round before each; at most 4,800 s a run, 9,600 s with the repeat |
| binaries | `wide-exe`: `cargo` of Rust 1.99.1, 36.1 MB. `wide-lib`: the first 36 MB of its `librustc_driver` |
| source | `wide-source`: the first 36 MB of this repository's Rust files at v0.5.35 |
| guards | Wikidata x4 and x1, `text`, `runs`, and `random` and `records`, whose full blocks use all 256 byte values as the binaries' do |

`inputs.py` makes the binaries from the toolchain that `rust-toolchain.toml` pins and the source
from git, and refuses any bytes but the registered ones. #3992's own inputs were one VM's
`/usr/bin`, which nobody else can make again.

## Rule (`score.py`, tested by `test_score.py`)

Each cell is the geometric mean of the 16 paired ratios with a 95% t interval on their logarithms.
A cell **gains** when the whole interval is below 1 and **loses** when the whole interval is above 1.

| corpus | required over 4, 10 and 20 threads | basis |
|---|---|---|
| `wide-exe`, `wide-lib` | each gains at one thread count or more, and loses at none | the owner's decision; PERFORMANCE-POLICY §2 rule 1 and §2b |
| Wikidata x4, Wikidata x1, `text` | no cell loses | the owner's decision; §2 rule 2 |
| `wide-source`, `runs`, `random`, `records` | no cell loses by more than 5% | §2 rule 3 |

- **PASS:** every line is met. #3992 may merge, under the ordinary gates at its exact head.
- **PRIMARY LOSS:** only Wikidata or `text` cells miss. §2 allows one repeat.
- **FAIL:** anything else. #3992 does not merge as it is.
- **INVALID:** not a final bundle of this plan at the dispatched pin, or one with an error, a missing round, a time that is not finite and positive, or differing hashes. No verdict.

The scorer reads the extracted final bundle through `cooperative.verify`. It prints `wall` and peak
RSS beside every cell and marks RSS growth above 10%, which §2 rule 4 has the PR report and weigh.

A `text` loss has no allowance here: those in §2 rule 2 need a Wikidata gain, which #3992 does not
claim. A smaller loss on source or a guard is accepted, and listed in #3992.

### The repeat

It is the whole grid again, and only a PRIMARY LOSS allows it. The i9's runner never runs a recipe
twice at one commit, so the repeat has a pin of its own: a commit on #3992's branch that adds the
first run's result to this README and changes nothing else the validator freezes. It keeps the
plan, and so the registration digest, the candidate and the baseline, and is reviewed and queued as the
first was. `score.py PIN BUNDLE REPEAT_PIN REPEAT_BUNDLE` then gives the final verdict, **PASS** or **FAIL**:

- a primary cell that loses in both runs is a FAIL;
- a primary cell that loses only in the repeat is a FAIL if it also loses over both runs' 32 pairs;
- the repeat meets the other two lines of the table, as the first run did.

With nine primary cells and no real change, chance alone gives a PRIMARY LOSS in 20% of runs, and a
FAIL after the repeat in 1.7% (20,000 simulated experiments with independent cells).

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
10.6 MB of this repository's Rust files. Source is a guard, and any gain on it is not a claim.

**Trial of this harness** on the same VM, 5b6a33cc against its merge base b48edda3, through
`ab run` and `child.sh`: six rounds, a check that it works and not evidence. `wide-exe` read 0.67 at
4 threads and 0.83 at 10, `wide-lib` 0.71 and 0.78, `wide-source` 0.98 and 0.95; every hash agreed.
These same files through `paired.py`, 25 rounds at 4 threads: `wide-exe` 0.686 [0.665, 0.705],
`wide-source` 0.989 [0.953, 1.036].

## Before it runs

1. A review of this registration by an agent that wrote neither it nor #3992, and full CI, at the pin.
2. A queue row on master with that pin and review, behind #3923 and #3940 (owner's priority,
   24 December 2026) and any release run. #3992's branch carries a row without them, only because
   recipe validation runs for queued recipes; it comes out before #3992 merges.

## What the review changed

| | #4006 | now |
|---|---|---|
| evidence read | `ab`'s raw lines, which are not archived | the final bundle, through `cooperative.verify` |
| repeat | "the same pin", with no budget and no scoring | a pin of its own, 9,600 s in all, and a tested two-run verdict |
| binaries | a gain in all six cells | a gain at one thread count or more for each, a loss at none |
| `wide-source` | no loss beyond noise | at most 5%, as for the other secondary corpora |
| guards | `runs` | `runs`, `random` and `records` |
| purpose | `comparative-development` | `transfer-confirmation` |
