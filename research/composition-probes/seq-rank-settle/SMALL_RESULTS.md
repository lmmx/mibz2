# The new rank writer reverses a short-block loss

**Withdraw the old i9 comparison.** The original reader with the old
producer (P) takes about 20% longer than stock (B) on the level-2
recompression. With the revised producer (U), exactly the same reader
takes **12.6% / 11.0% less time** on those same bytes, default / JCC-32B.
On standard x1 the U medians improve by 4.7% / 1.8%, but neither
interval excludes a tie. Neither variant advances by the
[frozen rule](SMALL.md). There was no second attempt.

The reader is unchanged. P uses #3940 at c92ce3b1. U substitutes just
`src/runs/ranks.rs` from 3e28f5db, proposed at measurement. B is
db20935f, already including #3628. These are caller results. Neither
the parallel measurements in #3940 nor a hypothetical second decode
above 1 GiB contributes to them.

## Paid reader times

[All 864 observations](results/small.tsv) · [paired results](results/small-summary.tsv) ·
[rule at 143c7dfe](https://github.com/lmmx/mibz2/blob/143c7dfed29383c1fc5fe95927ea6b8144c0b4ef/research/composition-probes/seq-rank-settle/SMALL.md)

Median trial / control with 95% paired bootstrap intervals. Each cell
uses 24 complete six-process groups on CPU 4. Lower is faster. The last
column is a separate paired difference for U against B in milliseconds
per call. Positive means time saved. Do not subtract the marginal medians
or divide two reported ratios to compute a paired effect.

| Input | Layout | P / B | U / B | U / P | B − U ms |
|---|---|---:|---:|---:|---:|
| Level 2 | Default | 1.205 [1.151, 1.241] | **0.874 [0.828, 0.897]** | 0.742 [0.696, 0.758] | +72.05 |
| Level 2 | JCC-32B | 1.196 [1.150, 1.262] | **0.890 [0.855, 0.939]** | 0.762 [0.720, 0.783] | +61.18 |
| x1 | Default | 0.921 [0.881, 0.972] | 0.953 [0.913, 1.002] | 1.053 [0.980, 1.093] | +20.16 |
| x1 | JCC-32B | 0.902 [0.840, 0.945] | 0.982 [0.887, 1.028] | 1.073 [1.035, 1.098] | +8.89 |
| Text | Default | 0.993 [0.935, 1.066] | 1.015 [0.985, 1.083] | 1.024 [0.922, 1.109] | −5.43 |
| Text | JCC-32B | 0.991 [0.931, 1.031] | 1.026 [0.975, 1.122] | 1.029 [0.985, 1.131] | −7.73 |

Both comparisons with stock on level 2 resolve in opposite directions.
U / B user CPU ratios there are 0.860 / 0.869. On standard x1 the
upstream change itself is slower in the aligned build. The aligned text
point exceeds the predicted 2% overhead, with a wide interval. CPU 4
reported 3,224 / 3,248 / 3,100 steal ticks across B / P / U processes.
The ratios are unadjusted. Do not pool these groups with the earlier
[separate reader comparison](RESULTS.md). U has no timing on the
distinct prefix or the other five guards.

## Where the short blocks go

[Coverage and initialization](results/small-coverage.txt) ·
[first failures](results/small-stages.txt) ·
[queue space change](https://github.com/lmmx/mibz2/commit/fc4e00282af6ff93b894c09b71299060dc86c076) ·
[strip reserve change](https://github.com/lmmx/mibz2/commit/326d4f1b2356c52743eac4ad7c77749f357c2986)

At level 2 both readers scan 1,049 blocks and begin 1,021 queues. We
first counted explicit queue exhaustion and success. To locate the
unexplained 515 failures in P we then traced each attempt up to its
**first** refusal, before stock replay. Neither audit contributes times.

| Outcome among the 1,021 attempts | P | U |
|---|---:|---:|
| Out of queue chunks in the front | 470 | 0 |
| Declined before induction after the front | 0 | 28 |
| Too little space to start the flat tape | 188 | 0 |
| Ran out of tape during construction | 327 | 0 |
| Settled | 36 | 993 |

The prediction of direct exhaustion on over half of attempts was wrong.
470 / 1,021 is 46.0%. P loses another 50.4% after that test. A completed
front still has to leave space for induction. U reserves a partial chunk
for each of 256 byte values and changes the strip bound. Its 28 early
refusals plus 28 later ones leave 56 blocks for stock. The result prices
the entire upstream file change. It does not separate the two changes
or prove that all other block geometries fit.

| Input | P initialized bytes | U initialized bytes | P / U settled |
|---|---:|---:|---:|
| Level 2 | 243,172 | 535,540,238 | 36 / 993 |
| Wikidata x1 | 170,095,160 | 291,729,976 | 232 / 232 |
| Text | 0 | 305,681 | 0 / 0 |

These are lengths newly initialized by the writer's `Vec::resize`.
They count logical writes. Memory-bus traffic can differ. In both versions
capacity grew there once per Wikidata stream. The repeated difference
on x1 is exactly 232 × 524,288 bytes, or 116 MiB. Text starts one queue
and eventually falls back in both versions. Every measured call includes
all clearing, failed attempts, replay, CRC, public copies and destruction.

## Checks and limits

[Byte checks and fault transcripts](results/small-checks.txt) against
bzip2 and stock covered all three inputs and layouts. In each layout,
the three executables matched on 1,024 edits and a source fault at each
of levels 2 and 9. The [disassembly record](results/small-machine.txt)
checks feature flags, executable identity and common hot kernels. B and
P are the original separate binaries. U changes only the producer in
the P source. Its build keeps the measured manifest, avoiding the
intervening version-only change to 0.5.36.

[Review of the original head](https://github.com/lmmx/mibz2/pull/4012#pullrequestreview-6496139119)
independently found a short-block loss on a 60 MB prefix. That review
was posted before our registration. Our rule preceded our own measurements,
and the full recompression includes the prefix. This is a targeted
reproduction, with no claim to fresh holdout data. The reviewer raised
no B5 objection to the old reader storage as a research overlay. A [separate review of #3940](https://github.com/lmmx/mibz2/pull/3940#pullrequestreview-6496489768)
raised no B5 objection to the revised producer at 3e28f5db in that
proposal. Neither review covers the complete U reader for production.
No old VM score or workstation result is transferred to U. [The old plan](i9/README.md)
was withdrawn before dispatch. Any fresh request first needs the
upstream outcome and a new comparison including both short block sizes.

**Why layout still matters.** The second review reports CI losses on
`random` of 6.9% / 7.4% at one / two threads for the upstream proposal.
It also reports that the stock `mtf_avx2_compact` kernel moved from
offset 16 to 0 within a 64-byte line in the reviewer's builds. Check
the actual reader programs separately. [Their addresses](results/compact.txt)
show offsets 48 / 48 / 48 for B / P / U in default and 0 / 32 / 32
aligned. Within each layout the mnemonic sequences of this kernel
match. This excludes a change in its entry alignment between P and U.
It establishes neither equal placement of other code nor the cause of
the CI loss. No U timing on random and no extrapolated CI score.
[compact.py](compact.py) checks the six measured hashes before recording
this one symbol, without running the decoder.

The [CRC and buffer checks](CONTRACT.md#checks-after-independent-review)
include the case that a harness using only `Read` can miss. As an additional
untimed check, both U layouts [matched bzip2 byte for byte](results/delivery.txt)
on all five other guards and the 2,671,200,000-byte distinct prefix.
[delivery.py](delivery.py) checks the compressed hashes, consumes the three
pipes in lockstep through EOF and requires all three processes to exit
successfully. To reproduce after the build below, use
`python3 -B "$d/delivery.py" "$w" "$inputs"`.

## What another clearing optimization would have to buy

The [scratch-zeroing STOP](../calling-thread-scratch-zeroing/README.md)
at #3998 measured about 45 GB/s for warm initialization. It wanted an
upper ratio below 0.98 on x1 and below one on two held-out chunks. The
new reserve increases the amount exposed to this operation on x1. At
the U medians, even a point gain of 2% requires 8.42 / 8.48 ms. Removing
all 291.73 MB of writer initialization at zero replacement cost only
reaches that line if the effective rate is below 34.65 / 34.40 GB/s.

[Executable price check](clearing.py) · [numbers](results/small-clearing.txt).
At the previous 45 GB/s, the extra reserve alone costs 2.70 ms.
Crediting U with **all** 6.48 ms of modeled initialization in every
observed call would still give an aligned x1 upper bound of 1.011.
This is a conditional estimate using another experiment's rate. It
does not identify the cause of U / P, set a limit on cache effects or
revise any measured interval. No new scratch variant or timing sweep.

## Memory

The first set of `wait4` peaks is censored. **Every** trial and stock
process reported 35,904 KiB. The input verifier reads whole files before
forking, giving a common floor. Ignore the printed 1.00000 peak column
in this check. [Separate peak-only protocol](SMALL_RSS.md) at 158316c85,
[raw](results/small-peak.tsv), [executables](results/small-peak-exes.txt),
[medians](results/small-peak.txt). With a 12,416 KiB parent all 54
child peaks cleared that floor. No new times were collected.

| Input | P / B peak default, aligned | U / B peak default, aligned |
|---|---:|---:|
| Level 2 | 1.008, 1.007 | 1.020, 1.017 |
| x1 | 1.012, 1.013 | 1.033, 1.036 |
| Text | 1.005, 1.008 | 1.015, 1.018 |

Each peak pair uses the median of three ratios. The updated producer's
median x1 process size is 25,704 / 25,800 KiB. The extra peak is below
the diagnostic 10% concern level, with more minor faults in both builds.
The timing decisions above are independent of this check.

## Reproduce this comparison only

From the repository root with Python 3.10+, Rust 1.99.1, GNU binutils,
bzip2 and the [pinned Git objects and inputs](README.md#reproduction),
use a fresh absolute work directory. Set `inputs` to the directory of the
two original files. No need to rerun the historical experiments. The
script checks the hashes of Wikidata, scale-16 text and the recompression.
In the archived run B and P were already built. The [executable hashes](results/small-machine.txt)
match the originals exactly. A rebuild at another path may change digests.

```sh
d=research/composition-probes/seq-rank-settle
w=$(mktemp -d)
git cat-file -e 3e28f5dbf0f0127ffd45c5b5cc27a22079e0b9ad^{commit}
bash "$d/small_build.sh" "$w" "$inputs" >"$w/machine.txt"
python3 -B "$d/small_audit.py" "$w"
python3 -B "$d/small_stages.py" "$w"
bash "$d/small_check.sh" "$w"
python3 -B "$d/small.py" "$w" "$w/small.tsv"
python3 -B "$d/small.py" "$w/small.tsv"
bash "$d/bufcheck.sh" "$w"
```

Run the two audits in order. Both edit only fresh instrumented trees.
The later CRC check addresses the review and runs separately from the
timed program. [verify.py](verify.py) replays the archived comparisons,
both the audit totals and the decision rule without running a decoder.

For the optional separate peak check use a small interpreter process,
with stdout from the probe discarded by the collector.

```sh
python3 -B -S "$d/small_rss.py" "$w" "$w/peak.tsv"
python3 -B "$d/small_rss.py" "$w/peak.tsv"
```

### Independent build directories

A local clean build with `small_build.sh` produced the same source trees
as the experiment. The six rebuilt executable hashes differed. The actual
`.text` sections matched byte for byte. After stripping debug and symbol
information and dropping the build ID the **whole executable files**
matched too. See [the four hashes per build pair](results/rebuilt.txt).
Both layouts of B, P and U returned SHA-256
`8c72a4c90d41d5b092a624252f184b840c6f8ecde65172b8d4fc5c18358299b3`
for the 3,697,000-byte mixed input from [owned_check.sh](owned_check.sh).
No times were taken from the new builds. Use
`bash "$d/compare_builds.sh" "$first_build" "$second_build"`
with two independent build directories and GNU objcopy to check this
property locally. Build flags, dependencies and host must agree.
