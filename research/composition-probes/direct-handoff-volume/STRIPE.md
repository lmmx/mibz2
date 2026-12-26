# The extra millisecond on the caller

The count of discovery checks gives no reason to shorten stripe zero.
In an older instrumented decoder that stripe **ran more slowly on
the first call**. In later calls with exactly the same data it
usually ran a little faster than average. The current kernel and
its worker-start behavior have no matching per-role clocks here.

[Rule](STRIPE-RULE.md) at `ab5dab1f4` · [42 i9 observations](stripe.txt) ·
[filter counts](volume/filters.txt) · [barrier ledger](BARRIER.md)

## Equal input lengths, unequal first-call costs

These are first calls from the core pass of the 0.5.33 i9 ×4
instrument. Each label after the caller means the combined counters
of the nine helper stripes divided by nine. Launch and joins fall
outside this bracket. One scan per place.

| Stripe | Elapsed ms | Enabled ms | M cycles | M instructions | Cycles/instruction |
|---|---:|---:|---:|---:|---:|
| Default caller | 3.8871 | 3.8872 | 19.186 | 31.930 | 0.601 |
| Default helper | 2.5241 | 2.5232 | 12.352 | 32.229 | 0.383 |
| JCC32 caller | 4.1793 | 4.1789 | 20.094 | 31.935 | 0.629 |
| JCC32 helper | 2.6897 | 2.6893 | 13.120 | 32.242 | 0.407 |

Elapsed time is instructions × cycles/instruction × enabled ns/cycle
× elapsed/enabled. On the first core pass, divide each caller factor
by its corresponding helper factor, taking rates after pooling.

* **Default** gives 0.9907 × 1.5678 × 0.9918 × 0.9996 = 1.5400.
* **JCC32** gives 0.9905 × 1.5463 × 1.0146 × 1.0000 = 1.5538.

All first-call checks passed. In both layouts, cycles per instruction
account for over half the log difference. The caller also took fewer
branches and mispredicted fewer of them in absolute count. Different
instructions per byte, clock rate and time off the CPU contribute
little to this **ratio**. Waiting for memory while scheduled would
still appear in cycles per instruction. An unmeasured helper could
have taken just as long as the caller.

**Repeat forecast missed.** Expected at least eight of twelve later
core calls to show a caller excess of 10% or more. Actual **zero**.
Median ratios were 0.984 and 0.983. Only one of the other 24 later
calls crossed that threshold. The harness reads the file once outside
the repetition loop, starts new workers each time and retains the
output through the timer only in repetition zero. Each discovery
interval ends before that call's disposal decision. Prior calls,
machine state and scheduling can change the next scan.

## A cross-check without merging counter passes

On the old first-call A pass, the caller retired 99.2% as many slots
as the mean helper in both layouts. In units of four slots per raw
`THREAD_ANY` cycle, retirement accounted for 37.1% vs 51.3% in
default, 35.5% vs 55.0% in JCC32. Fetch bubbles were also fewer
on the caller. Subtracting retirement and fetch left 111.7% and
111.6% of the original positive slot differences. Ratios can exceed
100% when a subtracted difference is negative.

On the separate B pass, issue counts were 96.9% and 95.5% of the
helper means. Subtract issued slots and four times the raw recovery
cycles. That leaves 100.2% and 98.9% of the respective differences.
The two remainders overlap. Neither identifies a cache or memory
charge. The [SMT interpretation](../../explorations/stage-counters-i9/README.md)
assumes an idle sibling. The raw counter records cannot verify that
assumption per stripe. No scheduler placement, L2 counters or
explanation of the first-call effect follows from this calculation.

## Does the work vary with position?

The scalar detector tests one two-byte pattern set every four bytes.
The default vector detector tests a five-nibble filter every two
bytes, including a small scalar tail. A slow check means a positive
probe requiring confirmation, even if no block follows. The costs
of individual checks differ.

| ×4, ten stripes | Scalar | Vector |
|---|---:|---:|
| Probes | 11,854,932 | 23,711,322 |
| Positive 32-byte windows | 13,706 | 7,086 |
| Slow checks including tail | 13,823 | 7,123 |
| Of those on stripe zero | 1,364 | 672 |
| Stripe zero / mean of other nine | 0.9853 | 0.9375 |
| Repeated probe positions | 0 | 1,458 |
| Full block magics | 1,724 | 1,724 |

The full vector count is **51.53%** of the scalar count. This missed
the below-half forecast. All other content conditions held. The
vector scan repeats two probes at each 64 KiB piece or stripe boundary.
The maximum repeated share was 0.00638% across the twelve input and
width pairs. At width eight on ×4 two three-byte matches belonged
outside their pieces. Canonical ownership filtered both.

The [independent counter](volume/filters.rs) agreed with **every**
recorded bit position on ×1, ×4, the long prefix and held 256 at
one, eight and ten stripes in both builds. Each synthetic case
includes six markers plus false cues, with 32 starting residues,
piece crossings and a valid last possible start. Only compressed
bytes go into the counter. The comparison consumes its output
separately. No decoder change.

## Reproduce

Use the repository toolchain, `origin/evidence` and the four inputs
from [the first comparison](S-HARNESS.md). From the repository root

```sh
P=research/composition-probes/direct-handoff-volume
d=$(mktemp -d)
tar -xJf "$P/volume/stock.tar.xz" -C "$d"
python3 -B "$P/stripe.py" | diff -u "$P/stripe.txt" -
python3 -B "$P/volume/filters.py" "$d" corpora "$S/inputs" | diff -u "$P/volume/filters.txt" -
```

The hardware reader is independent of the local input and toolchain.
The counter needs the held compressed file in `$S/inputs` and the
other three in `corpora`. Request twenty maps to ten stripes on the
target. The one- and eight-stripe counts inspect the direct detector
only. They say nothing about which route the public API chooses.
