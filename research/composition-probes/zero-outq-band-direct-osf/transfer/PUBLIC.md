# What the unforced comparison would require

This packet has **zero workstation spend**. There is no registration,
ready signal, queue entry or adoption request here. The candidate VM
screen is [a separate decision](PLAN.md). A future reviewer can
distinguish a change in the service profile from a change in the decoder
without reconstructing the dispatch condition from prose.

## Recreate native dispatch

[unforced.py](unforced.py) stages each exact decoder from [these
objects](REPRODUCE.md), undoes precisely the single VM bypass, and
asserts that the uninstrumented stock public caller matches 0.5.31.
Its default check compiles Rust metadata for the entire library and
the driver. [The fingerprints](logs/public-meta.txt) cover staged Rust
sources in sorted relative path order. The linked Linux VM executables
in the main study contain the admission bypass except for `vm`.
The unforced metadata checks give type checking only. A linked build
and target execution remain necessary for physical evidence.

```sh
python3 -B "$D/unforced.py" stock legacy ew early late
```

In a separately approved experiment use `--link` on this command to
compile in `$T/unforced/<arm>`, and `--link --witness` to compile in
`$T/unforced/<arm>-witness`. The feature, compiler options and driver
are the same as the timed build. Verify the compiler and source pins
and keep a digest of each executable. In this comparison `vm` would be
a second **identical** copy of the unforced stock executable at
`$T/unforced/vm/decode`. This is an order/noise check. Match the digest
first. Keep the primary denominator named `stock`.

Prepare a fresh data and results directory as in [REPRODUCE.md](REPRODUCE.md).
For a reviewed adapter set only `check.TARGET` and `measure.TARGET` to
`build.TARGET / "unforced"` after importing them. This keeps the input
paths intact. Require all six direct API byte and packet comparisons
using `check.cases()` and `check.full()`. Run the route witnesses
separately on the same compressed bytes and verify output sums.
For ten unrestricted threads the actual i9-10900K must admit placement
and use ten workers on ×4. Require 932 planned and finished tickets and
838,765,216 covered bytes from each transfer. A four-thread native
call should take public fallback. The VM witness's forced-four assertion
does not apply. Retain fallback, allocation and process telemetry, CPU
topology, affinity, quota, temperature, throttling and all run logs.

## Proposed interpretation for independent review

If a subsequent investigation earns budget, freeze one whole-output
screen. Compare the same five implementations with the extra stock copy.
Use all seven groups, schedule and validity checks from [measure.py](measure.py)
and [score.py](score.py) unchanged. Run 66 fresh ×4 processes at ten
requests, including the discarded first round, then 30 each for four
requests, ×1, text, runs, random and records. This leaves both lifetime
cuts in view against both precursors. Count all non-API costs separately.
Take the length and fold only from the independent plaintext. Keep every
planned observation and treat incomplete groups as missing evidence.

For this proposal keep the VM screen's 0.95 paired API bar, upper
bound below one, point below both precursors and median peak RSS
at most 1.025 of stock. Treat more than 2.5% paired API regression
on a guard, an absolute A/A drift over 2.5%, a route difference,
or any validity failure as a hold. Guard intervals are descriptive.
Report CPU, faults and through-sum even on a hold. Compare both
candidates independently. A favourable research result would still
need a separately reviewed production policy and proof.

One uninterrupted batch of 246 calls at even 0.5 s per call would
use 123 s. Allow 180 s for calls, 180 s for assembly, checks and
telemetry, 780 s for five paired release and witness builds and 60 s
for bundling. That is 1,200 s total, with no automatic repeats.
This is a planning bound. Require compiled validation, a credible
rehearsal within that bound and remaining cumulative budget before any
registration. A future authority would have to approve this work.
Verify the exact registration, source carry and reviewed head. Follow
the current cooperative lifecycle. Under [#3555](https://github.com/lmmx/mibz2/pull/3555)
the exact signal pin must carry the rows the runner would take,
`ab-recipe-validation` must have succeeded on it, and every `refs=`
tag must exist at its pin. Verify the actual remote tag and the
receipt and bundle digests before scoring. Never duplicate another
campaign's enabled row.

For a production transfer retain the stock public predicate and the
whole-attempt rollback, replace generated overlays with reviewed source
in Open and the existing bounded placement pool, and retain scalar
and malformed-input fallbacks. Keep U3's unsafe storage out of this
patch. Recheck #3497's edited-width invariants and validate the entire
public suite, fuzzing, limits, output order, CRCs and dispatch before
an independently reviewed adoption comparison.
