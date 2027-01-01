# 0.5.42 byte-run output • decision record before VM measurements

Start 2027-01-01 10:47:34 UTC. Reassess at +60 minutes if active, stop by +90
without a material route. VM only, no production, queue, streaming candidate,
C4 or short-input work. Independent review before any hardware request.

* Exact release 139e39d32f452fc86df4fcc0b93f2b9b2301da32 (both tags).
  Rust 1.99.1, locked release defaults, stock placement and matched JCC32.
  Primary is decode, one calling thread, Wikidata x1 (bench/wikidata.json).
  The 0.5.42 recalibration at f50e0f328 reports 228.325 ms wall, 45.595 CPU
  in RLE1 including 34.914 kernel, 9.531 CRC. A 10% time reduction needs
  22.833 ms. Even deleting all RLE1 user work and CRC cannot pay. No credit
  for extra CPUs, dropping checks, changing result type, or a warm start
  counted as a fresh result.
* Closest controls are single-thread-fused-settle (STOP, exploratory allocator
  retention), whole-output-provisioning r5 (parallel into, 4T tied reader),
  and owned-huge-first-touch (fragmentation / guard STOP). Test ownership
  return directly on today's compact route, without allocator knobs, page
  advice, a global cache or changing any worker kernels. Distinguish an
  opt-in storage contract from acceleration of existing fresh calls.
* Training diagnostic, x1. Record time, minor/major faults and CPU split on
  reserve, actual appends, CRC, disposal and total. Cross fresh and resident
  pages, pre-touch and pre-reserve. Inspect mappings independently. Reprice
  on actual inverted bytes with isolated copy, run finding and edited spans.
  Predict about 51k fresh first writes, under 2 ms reserve, most kernel time
  migrating to touch, few true runs. Reject a simple page explanation if
  faults fail to move or the CPU transfer is small. Quantify residuals.
  Micro costs need not add. Training is diagnostic only.
* Price and commit choices before paid comparisons. Only build a decoder
  variant when a measured oracle or matched control supports 10%. Separate
  fresh and sequential reuse regimes. Require a returned owned Vec or the
  identical Error (kind including fields, block and bit), no partial result,
  bounded by normal decoder storage plus at most one explicitly handed-back
  allocation with a declared limit. No new unsafe. Fail on discrepancies
  including corrupt streams, trailing inputs, concatenation or constrained
  storage where baseline succeeds. Charge acquisition, growth, fallback and
  validation. Check disposal and RSS separately. No global history.
* Screen 1/2/3/4, high thread requests, address-space limits and varied
  ratios including contraction, sparse edits and large runs. Matched fresh
  processes and alternating order within pairs. Hold out different inputs
  and both uninstrumented layouts. Report distributions and misses. Candidate
  for independent review only if primary paired time ratio <=0.90 in both
  layouts with 95% paired bootstrap upper <1, exactness and memory guards
  clean. Retain scoped failures. A lifetime-only result cannot pass fresh.
