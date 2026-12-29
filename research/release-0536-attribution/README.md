# Why did 0.5.36's gate lose 1.8% at 8 threads on code it did not change?

Claim `release-0-5-36`. **Prepared on 24 December 2026 and not run.** The owner's decision that morning retires candidate `06f2cce2` without another measurement of it (`docs/journal/decisions.md`), and this experiment would time it. The findings from the failed bundle stand on their own. The experiment is kept for the case that decision names: if the candidate holding #3910 and #3628 also fails, the mechanism is investigated. It then needs that candidate's commit in `run.sh`, a patch that restores its addresses, a `just` recipe and a queue row.

## The result to explain

The §3.5 preflight of `06f2cce2` against v0.5.35 is a VALID FAIL (evidence `59c7d4b6`, SHA-256 `1486e325…6fe82`; `release_preflight.py judge` gives the same verdict offline). Wikidata at 8 threads takes 1.0182 [1.0078, 1.0287] of v0.5.35's time, over 12 pairs. 11 of the 12 pairs are slower.

## What the bundle already shows

- **The route is the same.** The gate times `BzReader::parallel` over a file. The thread names in its rows show six lazy workers and the scanner, `TRIMMED_AT_EIGHT`, in both builds. #3910 changes only which decoder `BzReader::parallel_in_memory` picks, and this arm never calls it.
- **The instructions are the same.** Under callgrind, on a 4-CPU VM where the same kernel runs with three workers, every decoder function that takes more than 0.2% of the instructions executes the same number in both archived binaries, to within 22.
- **Only addresses differ.** One function changed size: `parallel_in_memory`, 10,025 to 10,202 bytes. Everything linked after it moved, 1,176,928 bytes of code by 192 and 274,374 by 176. The first group holds 87% of the instructions executed and keeps its alignment to 64 bytes. The second holds 0.4% and does not.
- **CPU time did not rise.** It is 1.0016 [0.9984, 1.0049] of v0.5.35's in the failing cell. The time lost is waiting, and time spent runnable but not running rose by 0.67 ms [0.09, 1.26] a call, summed over threads.
- **No other cell agrees.** The same code at the same addresses gives 0.9963 [0.9881, 1.0044] at 10 threads and 0.9889 [0.9783, 0.9995] at 1.

These leave two explanations: the new addresses cost time at 8 threads only, or the difference belongs to that run and not to the binary. The second has precedent. Over the 60 primary cells of this gate and of the three in 0.5.27 and 0.5.28 whose failures were on unchanged code, 5 lie wholly above 1 and 1 wholly below, where 3 in all are expected.

## The experiment, if it is needed

Five binaries at 8 threads, one CPU on each of 8 cores, on the gate's Wikidata corpus, with the gate's held spinner and settle. 60 rounds, each arm in each position equally often.

| arm | source |
|---|---|
| `base`, `base2` | v0.5.35, and a second copy of the same file |
| `candidate`, `candidate2` | `06f2cce2`, and a second copy |
| `corrected` | `06f2cce2` with `corrected.patch` |

`corrected.patch` writes the same choice without its redundant clamps. The two versions agree on all 1,123,200 combinations tried of threads, cores, CPUs and overridden threshold. `parallel_in_memory` is then 10,025 bytes again and every function is back at its v0.5.35 address. The library's plan tests pass with it. Built from one path on the VM, 1,883 of the 1,884 functions are byte-identical to v0.5.35's; the other is `parallel_in_memory`. The recipe checks the addresses on the i9 before timing and stops if they differ.

The copies test a third possibility: that a file's place in physical memory, fixed when it is written, favours one binary for a whole run.

## Rule

Ratios are geometric means paired by round, with 95% Student-t intervals. The two copies of a build are averaged within a round. The first line that applies decides.

| verdict | condition |
|---|---|
| INVALID | a failed, missing or extra run, different output bytes, or the wrong layout |
| COPY EFFECT | candidate / base wholly above 1, but two copies of one build differ by at least as much |
| PLACEMENT | candidate / base wholly above 1, and corrected / candidate wholly below 1 |
| LOSS, NOT RECOVERED | candidate / base wholly above 1 otherwise |
| NOT REPRODUCED | candidate / base wholly below 1.0078, the failed cell's lower limit |
| UNRESOLVED | anything else |

## What would follow

- **PLACEMENT:** a patch that restores the addresses is a repair with evidence. It goes through its own pull request, and the new candidate through §5c and one full §3.5 gate.
- **NOT REPRODUCED or COPY EFFECT:** the loss is not a property of the candidate's code, and no source change repairs it. The verdict stands, and what to do is the owner's decision.
- **LOSS, NOT RECOVERED:** neither explanation holds, and the change is not released until one does.
- **UNRESOLVED or INVALID:** recorded, with no repeat at that pin.

`corrected.patch` is not proposed for `src/`. Nothing yet shows that addresses caused the loss, and a version chosen for its addresses alone would be a way of drawing the gate again.

## The next candidate's code

Built the same way, master with #3628 merged changes the size of `parallel_in_memory`, `decode_parallel` and `State::fresh` and adds one function, `budget`. The streaming reader the gate times calls none of them. It moves 600,016 bytes of code by 2,448, 564,053 by 192 and 274,374 by 176, so its gate again compares the same streaming decoder at different addresses. A gate of this kind has about an 18% chance of flagging at least one of its eight Wikidata cells when nothing has changed, if cells are independent and the intervals exact (1 - 0.975^8).
