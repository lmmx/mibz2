# Correction to the CPU boundary, before computing sensitivities

26 December 2026. The original [occupancy](OCCUPANCY.md) argument said
the worker threads join inside the timer. The **borrowed jobs** do.
It was too strong to extend this to every microsecond of the workers'
CPU. Rust 1.99.1 [scope](https://github.com/rust-lang/rust/blob/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/thread/scoped.rs#L81-L85)
explicitly permits thread-local destructors to keep running. The direct
scanner uses explicit joins, the epoch drops its handles.
The end of a decoder call can precede the end of its last worker's
cleanup. Nothing here shows how much, if any, is outside the call.

The source check arose from reviewing T. Searches at `a60552acc7de`
covered `TLS destructors`, `automatically joined`, `scope returns`,
`thread teardown`, `worker exit`, `thread exit`, `pthread_detach` and
`after API return`. The [earlier stack work](../../../docs/notebook/2026-11-30-input-window-rss-trim-munmap-stacks/README.md)
locates worker frees. It does not bound post-return CPU in these calls.
Both the release and #3940 numerical results are known at this point.
Preserve those results and their forecasts. This tests their meaning.

## Account and sensitivity

Use T, W, E, Q, M and clock allowances as in [the caller argument](CALLER.md).
Let C be CPU physically within T excluding the sampler. Let R be worker
exit CPU after T included in the reported process CPU. Let C′ = C + R,
the caller CPU inside T plus the worker CPU charged through that process
reading. No claim that the observation captures eventual cleanup after
that reading. Then

    9T − Q + M ≤ 10T − C′ ≤ 9T + 2E − W − Q
    10T − C = 10T − C′ + R

Retain unrounded signs before applying margins. Only clip a negative
lower limit to zero for the physical hole, never when pricing C′. Keep
M as evidence solely about the caller. The original CPU floor applies to
C′. A bound on R makes it a bound on C as well. Without any cleanup
assumption the caller's own in-call CPU is at least M − (E−T)
or zero, whichever is greater. Also show a conditional upper limit
charging nine possible final workers the **whole** remaining envelope
E − T − read each. That assumes single-epoch direct success, completed
native scanner cleanup and no other workers. A missing API route
record leaves this a scenario. Use read and API margins separately.

* Check the standard library, the scanner and epoch joins and the
  order of the child clocks at both pins. Use every row. Verify the
  original formulas against the signed ones, including cases that
  previously clipped. Report zero, 1, 9, 45 and 90 worker-ms **total**
  post-return CPU allowances. These are stress amounts, not measurements.
  Find the uniform allowance at which the median packing floor could
  first reach 83.8800784 ms. From the previous median expect about
  352 worker-ms on ×4 ten. Expect neither the caller-only nor the
  whole-envelope physical bound to prove the target impossible.
* On #3940 recompute the signed ranges and find the total excess
  base cleanup over trial that would remove support for each ×4 mean
  CPU majority, or its positive stress lower limit. A saving in C
  is the saving in C′ less the excess cleanup. Expect the charged
  majority to survive all three and the physical one to need a
  condition. Report nominal and loose. Do not silently accept clipping
  in the dispersion split either. Check affected paired inputs exactly.
* Preserve and label the original statements. A violation of the clock
  or join contract invalidates dependent inferences. No extra timed
  measurement, code arm or change to the registered verdict.
