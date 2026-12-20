# 0.5.34: every public decode API against 0.5.33, paired on the i9

Owner direction, 20 December 2026 (`docs/journal/decisions.md`). The §3.5 preflight
(`bench/release_preflight.py`) times only the streaming reader, so it cannot show what a release
does to the other public APIs. 0.5.34's default-path changes act on different APIs: the scoped
`par_fused` default changes `BzReader::parallel_in_memory` alone, and the dispatch and V6b
changes reach `decode_parallel` and the streaming reader. This run measures each API separately,
so the release notes can say which API gained what, and so no API's regression hides behind
another's gain. Publication needs both this run and the preflight to pass.

## Contract

- **Builds.** Candidate: `src`, `Cargo.toml` and `Cargo.lock` of `7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b`, the `candidate_pin`, checked against the recipe's own commit. Base: `v0.5.33` at `3271d52f660922c0d5d08856b407fa67e069f665`, checked on the tag. Both are built with rustc 1.99.1, `--release --locked`, default features. Both use the same harness, the recipe commit's `examples/ab.rs`, so only the library differs. 0.5.33's library lacks one function the harness names, `parallel::with_general_from`. Only the general-dispatch research arms reach it, and none of them runs here. In the base copy that call returns an error instead, and the bundle keeps the diff (`base-harness.diff`).
- **Arms, each paired with the same arm of the base build.** Every arm's wall is ab's region, from opening the input to the arm's last byte.

  | API | arm | what is timed |
  |---|---|---|
  | `decode_parallel` | `mibz2-whole` | file read whole, `decode_parallel` returns a fresh `Vec<u8>`, every byte hashed |
  | `BzReader::parallel_in_memory`, read | `mibz2-inmem` | file read whole, the reader built over it, drained through `Read` into a 4 MiB buffer |
  | `BzReader::parallel_in_memory`, lent | `mibz2-inmem-lent` | the same, drained through `BufRead::fill_buf` (bytes lent where the reader holds them) |
  | `BzReader::parallel`, read | `mibz2` | the streaming reader over the opened file, through `Read` |
  | `BzReader::parallel`, lent | `mibz2-mem-lent` | the streaming reader over the bytes in memory, through `fill_buf` |
  | file to file, streaming | `mibz2-file` | `BzReader::parallel(File)` copied through a 4 MiB buffer into a new file |
  | file to file, in-memory | `mibz2-file-inmem` | file read whole, `parallel_in_memory`, copied into a new file |
  | file to file, whole output | `mibz2-file-whole` | file read whole, `decode_parallel`, the `Vec` written once |

  The file-to-file arms write beside the input, on the same filesystem, through the page cache. The output is written and closed inside the timed region, but not synced, because `fsync` would time the disk rather than the decoder. It is removed after the run's record is printed, so the unlink is never timed. Every byte is hashed as it is written, as the other arms hash as they deliver.
  `StreamDecoder::next_block` (`BlockGuard`, #3711) is new in 0.5.34, with nothing in 0.5.33 to pair it with, so this run does not judge it.
- **Corpora.** The Wikidata sample (`bench/wikidata.json`) and Wikidata x4, the sample four times over (838,800,784 output bytes). Beside them, `ab gen ... 16` generates text, records, random, pattern, onebyte and runs afresh. SHA-256 of every input is in the bundle.
- **Placement.** Unrestricted (`--unpinned --sysfs-state`, every online CPU, nothing held), as a user's process runs and as `bench-release-decode-parallel-x4` measures. 10 threads, the owner's cell. The settle comes from `bench/settle_policy.json`'s unpinned family (RELEASING §5.5).
- **Rounds.** 12 paired rounds, all sixteen arms in each round, in one `ab run`.
- **Budget.** One attempt, about 75 minutes of i9 time (`expect=75m`): 1,536 runs, each after the policy's 2 s settle. It queues behind `bench-retained-rank-breadth-i9` and never interrupts it.

## Decision rule (frozen before data)

`bench/release_apis.py judge runs.jsonl --threads 10 --rounds 12`. For each API, the candidate's
arm against its `@<base ab>` twin, `release_preflight.judge_runs` applies the §3.5 rule unchanged
(PERFORMANCE-POLICY §2 rules 2–4), twice:

1. on Wikidata x1, text, records, random, pattern, onebyte and runs. Any Wikidata wall loss (the paired 95% interval wholly above 1) is a regression. A text loss is weighed by the delegated envelope. A secondary corpus may lose up to 5% freely, up to 10% given a primary gain at least twice the loss beyond noise at the same thread count, and beyond 10% only with owner sign-off. Peak RSS growth is weighed by rule 4.
2. on Wikidata x4 alone, relabelled `wikidata`, so an x4 loss is a primary regression, never a secondary trade-off.

Secondary losses are judged on the point estimate, as PERFORMANCE-POLICY §2 rule 3 states and as the preflight judges them. There are 40 secondary cells (8 APIs × 5 corpora), and pattern, runs and onebyte decode in a few milliseconds at ten threads, so a point loss above 5% or 10% can come from noise alone. Such a cell is still a failure under the rule: above 10% it goes to the owner for sign-off, and between 5% and 10% it stands unless a primary gain twice its size justifies it. A secondary flag is not rerun ("one bench run decides").

**PASS** needs every API valid and passing in both. Valid means every run has the same output per corpus across all arms and builds, there are no run errors, every cell has all 12 paired rounds, and every required corpus is present. **FAIL** means a valid run with any regression, secondary failure or memory failure on any API: publication is held and the failing API and cell are reported. **VOID** means anything invalid, which is never a pass. A VOID is repaired and rerun once under the same rule. A FAIL is not rerun to chase a pass.

## Prediction, recorded before the data

From the component evidence on the release card:

- `BzReader::parallel_in_memory`, read and lent: the scoped `par_fused` default at all_10t. Wikidata x4 about 0.88, x1 about 0.85, text 0.74–0.80, runs and pattern lower still.
- `decode_parallel`: at ten cores, #3714 was neutral (0.9971) and V6b's 10-thread default 1.0005, so Wikidata x4 and x1 should be within noise of 1, likely inconclusive, a little below.
- The streaming reader, read and lent: within noise of 1. V6b's 1-thread gain of 1.5% is diluted at 10 threads.
- File to file: each follows its API, diluted by the write into the page cache. The in-memory arm should gain about 0.90–0.94 on x4; the streaming and whole-output arms should stay near 1.

The likeliest failure is a Wikidata loss on `decode_parallel` from #3714's change in route at ten unrestricted cores, measured there only within noise. If that appears, it is reported against that API.
