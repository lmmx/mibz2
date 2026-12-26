# Which CPU is actually inside the call?

**The median physical hole is at least 3.926 ms per place** on the
ten-place 0.5.38 ×4 calls under the nominal clock model. That lower
limit survives late worker cleanup. It says how much capacity is
unused, without promising that much can be recovered. The numerical
upper limit of 6.686 ms needs an extra term for cleanup outside the
call. Ignoring that possibility in the original clock argument was
an error.

[Correction and prior](EXIT-RULE.md) at `eb8c6cb52` ·
[All checks](exit_cpu.txt) · [Reader](exit_cpu.py).
Each relevant release and #3940 decoder explicitly joins the scanners.
The epoch only waits for the scoped closures. The pinned standard library
documents that distinction in [scope](https://github.com/rust-lang/rust/blob/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/thread/scoped.rs#L81-L85)
and [join](https://github.com/rust-lang/rust/blob/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/thread/scoped.rs#L293-L297).
A thread can still run cleanup after the borrowed work is complete.
The decoder has no permission to use the buffers after the scope.

Call R the worker CPU after API return that was still included in the
process reading. It excludes the sampler. The [outer clock](OCCUPANCY.md)
and [leader ticks](CALLER.md) bound the residual after charging the
workers' CPU through that reading. All 48 release rows and all 240
relevant older rows have nonnegative raw lower limits, including loose
margins. No clipping altered any number in these comparisons.

    physical hole per place = charged residual per place + R/10

## How much does this change the target calculation?

A **uniform** allowance on R in worker-ms. Each row gets at most
that allowance. Medians are over the original 12 calls at ten. The
last column compares the upper endpoint of the rounded observed median
to the median lower limit. This differs slightly from the median of
individual upper limits.

| Allowance | Median upper limit on physical hole (ms) | Floor for median after packing in-call CPU (ms) | Most median saving (ms) |
|---:|---:|---:|---:|
| 0 | 6.686 | 119.048 | 6.720 |
| 1 | 6.786 | 118.948 | 6.820 |
| 9 | 7.586 | 118.148 | 7.620 |
| 45 | 11.186 | 114.548 | 11.220 |
| 90 | 15.686 | 110.048 | 15.720 |

Packing just the existing in-call CPU into 83.8800784 ms would require
an allowance of **at least 351.683 worker-ms**, or 39.076 ms per final
background worker if shared equally. With looser margins, 340.683.
That agrees with the 352 worker-ms forecast. These are required
allowances for a bound to stop ruling out the target. They measure
neither actual cleanup nor how fast the call could run.

With no assumption about cleanup, the caller-only floor is 10.960 ms.
Even assuming only nine final workers can contribute and charging each
the entire remaining parent envelope gives a floor of only 32.052 ms.
Both are too weak to exclude 83.88 ms, as predicted. The archive
does not support an unconditional 6.72 ms speedup ceiling strictly
inside the timer. The **charged** 6.72 ms ceiling still describes the
cost of doing all the accounted CPU work within the call. Actual
end-to-end throughput can depend on work outside the API as well.

## The earlier handoff

On [#3940](BOUNDARY.md) each lower limit for *charged* CPU saved
exceeded half the mean API saving. For CPU physically inside the
timer, subtract (R base − R ranks)/10 from the charged saving.
The nominal majority holds if the mean excess cleanup in the control
is below the first column. Positive saving under extra error requires
the second.

| ×4 | Nominal majority, worker-ms | Positive with extra error, worker-ms |
|---|---:|---:|
| Default 10 | 24.998 | 45.283 |
| JCC32 10 | 27.860 | 52.653 |
| Default 20 | 29.201 | 50.008 |

The archive supplies no such bound. All three charged comparisons
passed their numerical forecasts. Even at zero excess the looser clocks
cannot establish a majority. Neither fact changes the measured API gain.

## Reproduce

Use the same [historical references](BOUNDARY-RULE.md) and the exact
rust-src component from the 1.99.1 channel manifest, with its digest
checked by the reader. The compressed source can be kept outside the
repository. It is read in place.

    curl -fsSL https://static.rust-lang.org/dist/2026-10-15/rust-src-1.99.1.tar.xz -o "$S/rust-src-1.99.1.tar.xz"
    python3 -B "$P/exit_cpu.py" "$S/rust-src-1.99.1.tar.xz" | diff -u "$P/exit_cpu.txt" -

The initial print of the last column used the displayed median alone.
The retained output shows that value alongside the version including
the 0.0005 ms API rounding margin. No counter or decision changed.
