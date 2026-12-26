# One x4 transfer comparison on the i9

**Decision.** Does carrying width and a word CRC from the seal through
post-edit spelling reduce fresh `decode_parallel` latency? If the
answer is yes, the next decision is whether to port the vector kernels
to the existing runtime dispatch. No product change or release is
part of this comparison.

The original work and all price-before-build commits are on
`research/settled-word-quanta`. The stable review branch
`research/settled-word-quanta-i9` carries the same evidence and a
separate pin for this experiment. Start with [the first screen](../DIRECT.md),
[proof and representation](../MOMENT.md), [the log](../LOG.md) and
the registration at `bench/cooperative/bench-settled-word-quanta-i9.json`
on the review branch.

## What is being compared

All six labels use the exact whole-output `examples/ab.rs` of
`1e842bc17d6df7b4390ad546ab805a904e9376f2` with its public
`mibz2-whole` arm. Source trees are exported from that immutable
commit. The unmodified decoder is `plain`. The matched control
adds the locked `safe_arch` dependency and unused observer feature
declaration. The contender is FIUW8 from the F13 build. No observer
is enabled. Its source and lock must hash to the exact local builds.
No PGO, stored index, machine-identity selection or reused output.

| Label pair | Flags | Role |
|---|---|---|
| plain-D, plain-J | ordinary release | absolute context only |
| matched-D, matched-J | AVX2, PCLMULQDQ, SSE4.1, SSSE3 | stock control |
| trial-D, trial-J | the identical four features | direct assignment, joint seed, fixed head |

D uses the normal layout. J adds the repository's
`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`.
Rust 1.99.1, commit `58cf8f9c35b355199727627d07ae34a4e2846d67`,
is mandatory. A stock regular fold takes 31 instructions in the
ordinary binaries and 27 in the matched pair. **Do not attribute
that difference to the algorithm.** Only compare trial-D with
matched-D, and trial-J with matched-J. Portable builds are independent
correctness witnesses. Their slow software-polynomial path is
unsuitable for shipment. Production transfer would need a separate
dispatch design and independent safety review of any unsafe change.

## Frozen forecast

The [released comparison](../results/f14/resolution.json) gave
125.7675 ms on the new tag. That number is the scale of the forecast.
The current baseline is the same-pin control in each pair. On x4 the
projected matched API savings average about 0.54 ms in D and 0.29 ms
in J across the two partitions, or **0.996 and 0.998** trial/control.
Forecast 0.990–1.010 in each, and no credible x1 or text loss.
Under stressed charges even this contender loses over a millisecond.
Expect a paired log standard deviation of 1.5–4%, with 2.49% on the
earlier released comparison. At that dispersion the 48-pair two-sided
half-width is about 0.73%. A result compatible with no change is
plausible. The target of 83.8800784 ms would require a much larger gain.

The mechanistic predictions are unchanged route acceptance, 932
captured and 876 eligible x4 Programs, 39–45% fewer output bytes
read by the CRC loop and 36–42% fewer products including setup on
eligible plus fallback Wikidata work. These are exact per-block
counts from the replay. On the i9 predict fewer retired instructions
for trial than matched in each of the two layouts in each batch's
validation checks. This last prediction concerns the entire process
region including file read, hashing and extra SHA. A missing or
multiplexed counter leaves this prediction untested. Do not infer a
branch or cache effect from it. Only the paired API measurements
settle the performance question.

## Decision and cost

Advance to a runtime-dispatch design only on a supported x4 API
gain without a credible Wikidata loss or unresolved guard conflict.
Record a one-layout win separately and investigate the sensitive
layout before further use. If neither interval supports a gain,
stop this version even when the signs agree. Stop on a loss. A
failed receipt or uncertain outcome establishes no speed advantage.

Run the ten-worker fresh-output route at the requested scale. No
worker scheduling change or new scaling claim. The smaller Wikidata
file also exercises setup with less amortisation. Text and text-x8
probe changes in eligibility and in the relative weight of sealing.
Random is a fallback guard. The ordinary pair checks the absolute
scale on the deployed instruction set. The matched pair isolates
the algorithm with static vector features. Both layouts are needed
because the producer and extension instruction counts differ.

Code inspection and exact byte counts identify the removals, but
cannot resolve overlap with other stages, worker placement, stores,
or the cost of retaining extra memory. The published comparison
with a 2.49% log spread measures different code. Even the 48 pairs
here may be insufficient. Two short batches bound effort and allow
release priority. The chosen grid uses the same balanced rounds
for all guards, with no second sample after looking at the first.

## Registered execution

One reviewed cooperative attempt, two balanced batches, one discarded
warmup round per batch, then rounds 0–23 and 24–47. Each round uses
the standard rotate-and-reverse order on the six labels for each of
five inputs at ten threads. Each label occupies every position equally
often in each batch. Unpinned, all CPUs allowed, 100 ms prespin,
ordinary sysfs state, 30 s outer settle allowance, `--settle 0`.
Expect roughly 12–20 minutes of physical effort including builds
and identity checks. Hard registration bounds are 1,800 seconds
per batch and 3,600 seconds for the attempt and investigation.
A failed, invalid or inconclusive attempt gets no replacement run.

1. [The pinned controller](controller.py) responds to `env --facts`
   by staging, building and auditing the six exact executables.
   [Assembly](assemble.py) uses isolated release targets in the
   checkout's writable target directory. [The validator](parity.py)
   finds the actual producer, copy and CRC cycles, checks their effects
   and saves compressed disassembly. [The cache](cache.py) publishes
   only complete builds under the exact ready pin. The ordinary
   passive environment reading is retained with a new
   `machine.env.sq_builds` fact containing every source, feature,
   lock, harness, executable and machine-code receipt. Check that
   entire fact for equality across batches.
2. Verify the existing four-line descriptor and the single compressed
   member, join it into a single read-only 47,419,732-byte file and
   verify its SHA-256. An arm reading a whole file must receive those
   bytes. The descriptor remains the registered input. Before each
   settle, check that *each actual executable* decodes the joined
   input to 838,800,784 bytes, ab hash `0bb184f44d120804` and SHA-256
   `02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`.
   Use the harness's extra SHA and request inherited counters only
   during this single identity check per arm and batch. Retain the
   checks beside `machine.settle`. Discard check timings. Then run
   the original settle command.
3. For both warmup and measured rounds the controller executes
   the original plain-D `ab run` with all arguments unchanged.
   [The child](child.sh) calls the appropriate binary's ordinary
   `ab child mibz2-whole 10 FILE` with SHA and counters off. It
   checks the executable, receipt, output length and error after
   the child returns. It passes on the original JSON line unchanged.
   Preparation and wrapper work is outside all the child's spans.
   The in-memory output is freshly created by the library each time.
4. The stock cooperative verifier checks ordering, machine regime,
   checksums, totals and attempt completeness. [The scorer](score.py)
   also checks the archived per-role code, mandatory x4 validations,
   identities, output hashes on every measured cell and timer
   consistency. For this whole-output arm require `read_s`, `api_s`
   and `verify_s`, and their sum at most `wall` plus 52 microseconds
   for decimal rounding. The streaming end marker is absent.

## Readback

Report 48 within-file, within-global-round ratios per layout using
the repository's geometric mean and paired 95% t interval in log
space. Report each batch point as well. The focal quantity is
`api_s` on Wikidata x4. A win in a layout needs an upper endpoint
below one. A loss needs a lower endpoint above one. The central
prediction is two lower point estimates. State separately whether
both layouts, one or neither establish an improvement. Report the
forecast error. Keep a credible gain in a single layout visible when
the other is neutral, per PERFORMANCE-POLICY §2b. No pooling across
layouts, outlier deletion, ratio vs the historical value or additional
attempt to tighten an interval.

Check API and whole wall separately on x4, x1, text-x8 and text
using the shared primary trade-off function, and flag credible
random losses over 5% for the standing secondary assessment.
A credible Wikidata regression takes precedence. Flag conflicts
and any owner-reserved trade-off. Report CPU, peak RSS growth
in percent and MiB, absolute times, read and verification spans.
Weigh memory under §2 rule 4. Reserve capacity and measured peak
RSS differ. See [the bound](../results/f14/capacity.json) and
[vector replay](../results/f14/reserve.json). More than 10%
growth calls for explicit assessment. It is no automatic veto.
The transfer screen confers no adoption authority.

## Reproduce without measuring

Run from the repository root at the ready pin, using the repository's
pinned compiler and the signed-off inputs. Set `p` to
`research/composition-probes/settled-word-quanta`. The F13 replay
instructions are in [the methods](../MOMENT.md). Use the following
for the six parser-only builds and the local machine-code audit.

```sh
set -eu
tmp=$(mktemp -d)
for layout in D J; do
    for role in plain matched trial; do
        python3 -BS "$p/i9/assemble.py" "$tmp/f14-$role-$layout" "$role" "$layout" --design FIUW8
    done
done
python3 -BS "$p/i9/freeze.py" "$tmp" FIUW8
cmp "$p/i9/frozen.json" "$tmp/f14-frozen.json"
python3 -BS "$p/i9/test_protocol.py" -v
python3 -BS "$p/i9/score.py" --carry "$(git rev-parse HEAD)"
```

Run `just validate-bench-settled-word-quanta-i9` on the registered
review head for the [CI dry run](../validate.py). This checks source
carry, exercises the fixture verifier, reproduces all six executables
and uses `ab validate run` on the full argument grid. It needs no
benchmark input, elapsed-time sample or counter. The corresponding
row on the review branch is a validation input. Only a separate
authorised queue submission to the default branch can request a run.

The scorer requires a checkout matching the registration. After the
one authorised attempt, pass the unpacked **final** bundle directory
as the additional positional argument. A batch-only or mismatched
receipt cannot support a verdict.
