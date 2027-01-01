# Independent decoder work from 0.5.42 • STOP

**Keep [published 0.5.42](https://github.com/lmmx/mibz2/commit/139e39d32f452fc86df4fcc0b93f2b9b2301da32).**
No speed checkpoint qualified. The one complete API candidate eliminated
a real copy but the two layouts disagreed. The remaining trials found
either insufficient coverage or higher cost than the work they removed.
There is no measured cumulative speedup, no new physical throughput,
and no supported extrapolation to either milestone.

The branch is a research record. The complete source, forecasts and
raw outcomes through the extra tests are pinned at
`2de3fe85ead83c0ba7119128b21bf51f4ac24f14`. Only this notebook and
one frontier delta differ from the starting checkout. Experiments
operate on exports of the release. No new unsafe Rust, integration of
other branches, new API, workstation request, release or default change.

## Decision

At 838,800,784 output bytes, the [0.5.42 physical reference](../../cost-map/calibrations/v0.5.42/calibration.json)
is 103.973 ms whole at ten workers, about 8.07 GB/s. The 10 GB/s target
needs 83.880 ms. Five percent needs 5.20 ms or about 52–66 worker
CPU ms at the [registered sensitivities](PLAN.md). Do not infer a
streaming rate from a direct whole-output service test. #4237's c04
intervention added 5.9 ms whole and only 0.5 ms in ordinary streaming
for 74.8 added CPU ms. No assumption of symmetric savings on other
files. About 210.66 CPU ms of kernel work in chase and spelling stays
paid. The morning and [afternoon readbacks](https://github.com/lmmx/mibz2/blob/f1cdfbaa0ee14ee5e64f81aa959eb3e74fb65e6d/docs/journal/2027-01-01-performance-research/afternoon-readback-and-successors.md)
and the [one-hour decision](REASSESS-60.md) explain the scope.

Time ratios below one favour the new code only for like-for-like work.
E2 and E12 divide the **added** work alone by the original direct
service. Their ratios must be smaller than the removable fraction.
E6–E11 are exact counts or counterfactual prices. A clock for an
unimplementable free oracle would be misleading.

| Step and frozen source | Screen and measured result | Verdict |
|---|---|---|
| [E1](E1.md) 90b1511a | [Reuse the spent rank queue](E1-result.md). Whole W4 wiki 0.929 D [0.786,1.069], 1.123 J [0.895,1.368]. h06 1.042 D, 0.909 J. | Inconclusive. No confirmation. |
| [E2](E2.md) 2ae9ce24, [paid](E2-paid.md) 37926c5e | [Four-link recognition](E2-result.md) cut 7.59% of visits but cost 65.7% / 68.4% of direct time. | Stop at 8.66× / 9.02× break-even. |
| [E3](E3.md) 1f392d29 | [Defer narrowing](E3-result.md). Chase 2.035 / 1.725, full direct 1.389 / 1.306. | Stop. Hot loop shrank, flush scalarized. |
| [E4](E4.md) e99acbb2 | [Split the flush](E4-result.md). The compiler packed only the short terminal path. | Code gate failed. Two wiki files unscored. |
| [E5](E5.md) cab330cc | [Known-head literal packets](E5-result.md) reached 3.20 codes/group. Spelling and CRC 1.284 / 1.272. | Stop on both files and layouts. |
| [E6](E6.md) 5d29cdeb, [finite](E6-bounded.md) cab23b19 | [Dying operands](E6-result.md). Cold coverage 97.24% free, 31.80% in bounded slabs. | Below the finite-storage threshold. |
| [E7](E7.md) 24b3283c | [Whole tape substrings](E7-result.md). 1,061,507 matches, issue estimate 6.06 CPU ms on ×4. | Below 10.4 even with cheap lookup. |
| [E8](E8.md) 57cc2462 | [All shared origins](E8-result.md). 764,604 possibilities, best per block saves 2.281% of induction proxy on wiki. | 2.69 CPU ms even scaling all induction. |
| [E9](E9.md) 26aaf6b3 | [Whole-band displacement](E9-result.md). Verified ordered ranks, either translation usable on 3.745% / 2.449% of wiki / h06. | Too few visits. |
| [E10](E10.md) ad32f93b | [Resolved successor band](E10-result.md). 784,955 fewer wiki visits, 0.60 CPU ms net optimistic. | No room for missing costs. |
| [E11](E11.md) d3c8f27d | [Incoming uniformity](E11-result.md). 1.87% of visits pairable, −12.52 CPU ms after charging inverse. | Reverse stops. Forward only is worth checking. |
| [E12](E12.md) e5a94487 | [Pay just for recognition](E12-result.md). 26.8% / 24.5% of original direct service for at most 14.74% fewer visits. | Both costs exceed free benefit. |

**No combination.** The [plan](PLAN.md) required confirmation, then
direct and conditional comparisons in all four cells. Zero standalone
variants earned promotion. E4 replaces the failed inner loop of E3
only in a diagnostic. E11's union is a mathematical upper bound.
The E1 observer snapshots **before** its first altered action supply
the untouched post-edit links to later experiments. No new driver
uses E1 for its control. All full-call scores retain every observation,
including high VM steal. All tested subsets and upper bounds are
mechanism-specific, not impossibility results for other decoders.

## Verification and limits

* The [full calls](evidence/E1.tsv) use independent output, raw reference
  reads after the timer, 12 paired rounds wiki and 8 h06 per layout.
  Every call compares bytes and EOF. ×4, six guard files and native,
  sequential, stream and memory paths have **one pair per layout**.
  These are parity checks. They cannot establish guard speed or
  non-regression. c00 and c04 were built but reserved for confirmation.
  D is the default build and J aligns fused branches, conditional
  branches and jumps at 32-byte boundaries. See [binary identities](evidence/E1.json),
  [control](evidence/base-code.json) and [candidate](evidence/E1-code.json).
* The [differential](evidence/E1-errors.tsv) checks 108 case/API
  outcomes in both builds and both arms. It preserves output and reader
  prefixes, error positions and fallback. [Extra checks](evidence/E1-tests.log)
  pass two feature checks, 199 targeted unit tests, one explicit
  932-program comparison against the bypass, and 22 integration tests.
  Six tests were ignored in the filtered library run, including the
  bypass case run separately. The whole crate suite was not run.
* Kernel replays use 232 wiki and 136 h06 joined blocks, checked
  against an independent single walk. Induction uses 233 and 136 stock
  captures. The extra wiki block is outside the joined sample.
  The diagnostics hold a fixed input set in RAM or stream per-block
  snapshots. Their scratch allocations, free matches and VM timings
  do not certify decoder RSS, error semantics or deployment feasibility.
  Only E1 was an API overlay. E1 keeps one already allocated queue
  per active worker through the synchronous call. The six guards
  reached the same results. No fix to the independent capacity abort
  is present.
* Rechecked at 14:42 UTC. Master bc8d29923, dated readback f1cdfbaa0,
  evidence e2cf77b8d. The updated one-worker and safe-runs heads
  7fe2c0b2b and 9c9bc4f73 supply registrations, no new physical price.
  The span rescue, sparse/compact route, in-memory, long-run, raw LF
  and capacity work stayed separate.

## Reproduction

Run at this branch head from the repository root. Python 3.12 suffices
to check all recorded scores, digests, order, code inventories, negative
gates and differential rows offline.

```sh
P=research/composition-probes/independent-rank-emission
python3 -B "$P/replay.py"
```

For a new experiment use Linux x86-64 with AVX2, BMI1 and PCLMUL,
Rust 1.99.1, binutils, a C toolchain, taskset, CPU IDs 0–3, 100 Hz,
cgroup v2 and scratch space for the corpus and separate builds. The
VM was a Xeon Platinum 8573C with a four-CPU quota. Run without other
compute jobs. The notebook never invokes a workstation recipe.

```sh
git fetch origin bench-data refs/tags/v0.5.42:refs/tags/v0.5.42
git cat-file -e '21f17ee6f953542e4b5af5fb3642739f47c90245^{commit}'
cargo fetch --locked
export S="$(mktemp -d)"
bash "$P/reproduce.sh"
```

The [recipe](reproduce.sh) makes a local shared clone in fresh scratch,
uses the parent object's immutable history, and puts new rows under
`$S/notebook/$P/evidence`. Keep the parent checkout while rerunning.
Use `prep` as its argument in a separate scratch directory to check
the archive setup alone. [File hashes](files.json) include the exact
compressed and libbzip2-decoded inputs. [Specimen fingerprints](evidence/specimens.txt)
cover live tapes, link targets, used dictionary words and order-independent
capture membership. The fixed block counts and deterministic gates
should reproduce. Worker assignment, clocks, code addresses and
build-path-sensitive hashes may vary. E4 is expected to stop before
timing under the improved code audit. Its two historical files only
exist in the archived run. The full rebuild steps were executed during
the investigation. The assembled script's preparation and the offline
replay were checked separately.

## Reopening condition

Start 13:18:55 UTC. No material advance reset the progress clock.
The next producer would have to supply a nontrivial set of already
known continuations during rank generation. For the E12 matching
ceiling the entire new work must fit under 10.43% of direct service
even for a complementary step. A general scan misses by about
2.35× at the best measured median, before any edits. Reopen on a
new producer invariant or independent calibration that changes the
price. There is no identified implementation meeting this condition.
The research branch is the requested handoff, with no CI promotion,
PR, physical submission or release.
