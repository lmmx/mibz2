# Independent synthesis paused for validation

Owner instruction received 13 December 2026 at 00:40:43 UTC. **Paused until explicit resumption.** No timer, successor, barrier, lease or automatic renewal. The earlier outer limit was 15 December 2026 at 17:27:50 UTC. It grants no authority to restart. The research branch is `research/independent-evaluation-1212` in lmmx/mibz2, based on `e5275876c83a0e3d7157a6d29cd988e7906657b8`. The isolated local worktree is `/workspace/evaluation`. A fresh checkout of the branch plus the pins below suffices.

[Research index](INDEPENDENT.md) · [Reasons for rejecting an approach](REASSESSMENT.md) · [Last result and proof](meetings/README.md) · [Last open intervention](https://github.com/lmmx/mibz2/blob/beae00713b660d9d602a4bd8bbf81bc7b7b6db0d/docs/journal/2026-12-08-exchange/interventions/2026-12-13-0028-independent-landings.md)

## Readback

The campaign is independent. No synchronous turn, claim, registered workstation experiment, workstation access, queue change or turn lease was taken. Nothing is waiting for a seat. The only live process at the instruction was a local repeat of the four-thread experiment. It completed normally. The 12-round and 30-round files, including both warmups and environmental observations, are in [meetings](meetings/README.md), commit `ba6dd2a02391ad38a3cb134332e08a4a3bb7059c`. Both reductions were checked. The handoff shell wrapper groups the separately run commands and has been syntax checked. There is **no outstanding local or remote run to poll** for this inquiry. Other people's jobs remain theirs.

The objective is exact 838,800,784-byte delivery on the i9-10900K in 83.88 ms against the 151.92 ms reference. This inquiry has no such result. All my measurements are on a development Xeon VM. The evidence for transferring a change is strongest for the real reader below. The most promising mathematical question is different.

## What is worth validating first?

**1. Measure the incremental value of the diagonal edit inside the real segmented writer.** Use the actual reader with identical placement of the scanner, workers and consumer across arms. Compare `edit` to `tour` and both to `open`. Keep block and combined CRC, ordered return and the fold. Check the diagnostic activations and peak memory as well as elapsed time. The actual order of comparison matters. In [the four-arm whole-block pool](replication/COMBINATION.md), the joint implementation was .8930 of stock and .9639 of tour at three workers. In [the separate public reader](reader/README.md), the three-worker paired medians were .8619 of stock and .9614 of tour, the latter faster 6/10. At ten requested, edit/tour was 1.0015 with 5/10 wins, and the serial route gave 1.0576. This is uncertain incremental evidence. Changing the dispatch, consumer and core placement changes the question. [D's physical placement result](https://github.com/lmmx/mibz2/blob/9e7f61681b274dccb7d64c51e11b01a62e1cf06e/research/composition-probes/scanner-edge/README.md) is particularly relevant. Do not transfer a VM ratio to the i9 or add an isolated saving to the reference.

* `fdd579cb20673d24c18fb6299c127368bcc78702` — [reader/build.sh](reader/build.sh), [reader/patch.py](reader/patch.py), [reader/run.py](reader/run.py), [reader/check.csv](reader/check.csv), [reader/times.csv](reader/times.csv), [reader/summary.txt](reader/summary.txt). Script pins the real driver at `a93a3c257086fa3bbe7f82fa9e6fbbc6900f543c` and tour at `12d5507aaeedc349670b2d10fdbaa901b0cfa8a0`. Rust 1.99.1, fat LTO. The archive transform creates an experimental decoder. No production source change on this branch.
* `fc24c422207c48bc5b23294e3d9b24b51d825b29` — [replication/adapt.py](replication/adapt.py), [replication/finish.sh](replication/finish.sh), [replication/interaction.txt](replication/interaction.txt), [replication/edit-cert.txt](replication/edit-cert.txt), [replication/edit-altered.txt](replication/edit-altered.txt). This historical pool script deliberately restricts affinity to the first four allowed CPUs. Its 9-worker route oversubscribes. Use the public arm for a primary i9 comparison.
* `27dd6a2a03bdbeb97ff40bc5bd1b195854fe553a` — [diagonal/DIAGONAL.md](diagonal/DIAGONAL.md), [diagonal/projection.hpp](diagonal/projection.hpp). `b48633e97a7de95b1dc2443d6d962630cd0b3375` — [diagonal/SEAMS.md](diagonal/SEAMS.md), [diagonal/grammar.rs](diagonal/grammar.rs), [diagonal/guard.rs](diagonal/guard.rs). Review the difference between detecting candidate quartets and accepting them in finite order. On one copy 12,029 count edits. Preserve crossing seams, the primary cut, zero-length labels with nonempty links, closed or competing cases, over-cap refusal and short-orbit fallback. The implementation pays for a guarded retry. Production transfer still needs integration of scratch lifetimes and capacity limits, malformed input and fallback review, and the workstation's normal measurement controls. All 26,567,581 retained visits per copy of large blocks are still present.

**2. Independently check the order and ownership claims.** The strongest new invariant for generalization is [laminar landing intervals](landings/README.md), `327f38e26f8582fa50c99e92c08c5b78fc1ced1f`, and [fixed last strips](tails/README.md), `3963dc2e72a25d779079f7e24b9ba1010fa19453`. Check [incoming.hpp](landings/incoming.hpp), [shared.hpp](tails/shared.hpp), [solve.hpp](tails/solve.hpp) and the seven-row [witness](tails/first.txt) against an independent unshared call tree. The auditor should explicitly try delayed publication, short cycles, self-return, coincident landings, equal-priority siblings and mixed contacts. The simple permanent predecessor carries 10.56M of 15.37M decisions on entry. Only 34 late positive decisions under J. This is exact raw inversion. It removes both interval searches for the answer in this realization, with significant posting, stack and auxiliary space costs. The [paid readers](public_width/README.md) at `f343b6d5c133ba02f0c80c4d79a7a23d69490928` rejected the earlier eager, delayed and whole-width executions. They did **not** time the new fixed last-strip implementation. The better reverse traversal still cost 2.862 times the tour. A cheap consequence alone does not justify a port of the entire map.

**3. If measuring supplied execution, include independent whole blocks and first output.** The [line dates](line_dates/README.md), `d5234fd9f044f532ac46c6a9de5d716f69a80e59`, assign a date and worker online. [Exact per-worker prefixes](prefixes/README.md), `2b9a963d366ffac567bb4e3fe872da8899277781`, use just the opening ordinal, closing vector and two endpoint lines, but preserve too much sequential dependence. [Collective phases](meetings/README.md), `ba6dd2a02391ad38a3cb134332e08a4a3bb7059c`, give the earliest acknowledgement of every ordered prefix under the stated model. Inspect [cause.hpp](meetings/cause.hpp), [plan.hpp](meetings/plan.hpp), [time.cpp](meetings/time.cpp). All 431 decoded blocks and CRCs were verified before timing. Four real threads checked all output after every run. The supplied x1 timing omits the compiler, resets, full reader, CRC and consumer. F takes 594 meetings, B 360. Their paired B/F elapsed ratios were 1.086 and 1.000. P protects the first block in 365 meetings. U, ignoring the extra dependency graph in the decision, takes 369. W assigns whole blocks, 62 meetings and .928 of F, 23/30 wins in the repeat, 1.024 in the initial sample. VM variation was large. There is no case to assume fewer barriers buy a wall win. For an actual decoder the partial program, cost of discovering dates, loan lifetime, allocation cap, sequential CRC and delivery must all be charged. The current harness keeps all buffers allocated.

## Reproduction and transfer

Use an otherwise clean checkout of this branch for the historical scripts. In the following shell, `root` is the repository root. The scripts recover exact committed inputs and archive the historical sources. Some need Git access to the pinned objects, GCC 14, AVX2, BMI2, PCLMUL, OpenMP, Python 3 and bzip2. Use the same rustc 1.99.1 for paid comparisons. The Bash examples retain outputs in a new scratch directory.

~~~bash
root=$(git rev-parse --show-toplevel)
cd "$root"
s="$root/research/synthesis"
work=$(mktemp -d)
data="$work/data"
bash "$s/diagonal/replay.sh" "$data"
bzip2 -dc "$data/wiki.bz2" >"$data/gold"
sha256sum "$data/wiki.bz2" "$data/gold"
~~~

Expect `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` and `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`. Input pins are `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a` and `41c03a5b22d630adb171231f5225da348b8055af`. Local /tmp/pin is a convenience, not a dependency.

~~~bash
export RUSTUP_TOOLCHAIN=1.99.1
rustc --version
bash "$s/reader/build.sh" "$work/reader"
(
  cd "$work/reader"
  python3 "$s/reader/run.py" "$work/reader" "$data"
  python3 "$s/reader/score.py" times.csv >summary.txt
)
bash "$s/landings/replay.sh" "$work/arrival" "$data" 3
bash "$s/tails/replay.sh" "$work/last" "$data" 3
bash "$s/line_dates/replay.sh" "$work/dates" "$data"
bash "$s/prefixes/replay.sh" "$work/prefixes" "$data"
bash "$s/meetings/replay.sh" "$work/meet" "$data"
~~~

For a separate measurement of supplied x1 execution, add `price '0 1 2 3'` to the last command with four permitted processor IDs. The default checks the recorded reductions, controller and schedules. On the real reader check `check.csv` for 1,724 blocks, fold 2207528678264994632, 932 large-block admissions in the appropriate diagnostics and 106,270,324 visits. Record CPU placement, compiler, paired elapsed and peak memory. Equality to the nominal 151.92 ms control must be established on the target build and consumer. The reader driver and the earlier pool have different consumers.

## What to carry forward on explicit resumption

The diagonal is one example of a more general principle. Some consequences can be indexed at the action which already knows their physical location. The proof does not require repeated spelling. In [the packet test](in_place/README.md), `5953ad23e5e6e2a8e42a32382a5f48f9c5614727`, one shuffle advanced the alphabet and placed the letters of several unrelated closed runs into output records. It measured .908 of a matched C++ payload-to-run comparison. It receives the headers and leaves inversion, validation and delivery outside. In [the placement trial](valuation/README.md), `2900a88a83dbe022fcf8e4341b55c8b7880826a0`, an externally prepared 43.93 MB program looked attractive through the real reader. Its preparation from runs alone was about 5.9 seconds per copy. That is the clearest warning against treating a supplied result as its own acquisition.

**Outstanding question.** Can the earlier action that knows where a reply belongs also decide the next necessary change of caller or origin, so a group of unrelated intervening steps incurs no individual discovery, ordering or lookup? In particular, can the fixed last strip and its narrow self-return exception be combined with a certificate of which ordering gaps really matter? The [inverse design result](https://github.com/lmmx/mibz2/blob/efeced977374db823bdc0a4fadf150ea7dc0467c/research/inverse-floor/gaporder.md) and the [foundations example](https://github.com/lmmx/mibz2/blob/fcb97932a/research/foundations/origin/README.md) motivate that question. No construction combining them has been tried. The gap test currently receives lap positions and prefix lengths. The joint-information result gives substantial side information. Neither grants those observations to a decoder. Reject a representation that still needs to recover each hidden visit, issue a transfer per visit or obtain an equally expensive preliminary order. The threshold calculation above is a concrete case where simpler information made nearly the same physical choices.

No successor or next experiment is running. The complete [index](INDEPENDENT.md) preserves the other constructions, relevant negative results and their local assumptions.
