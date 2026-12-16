# Direct placement with local capacity budgets

Frozen before new timing. Based on adbfb8d9dcaad2b020b4405e6fc04b382bb6be94
with production src 9747fed2cff1fe6110ac5ec6b416f1c0be1de68d.
The [older registration](../pool-contiguous-output/README.md) and the
two-batch physical readback 590989db at
a5ae4b37e3a961a3e2a38b159eeaed4508ca7640 give a paid ceiling for the
architecture. The 10T i9 returned Wikidata at 4.49 GB/s, 9.0% less
API time with 8.65% less CPU. At 8T long text took 10.2% less API
time but at 10T it took 6.2% more. These are joint measurements.
They do not prove why. All previous workloads are development data.
Preserve [the pressure counterexample](../../../frontier/deltas/2026-12-15-pool-contiguous-output-pressure.md)
and the independent bounded, linear successor at
39bc105bb927e1b77f5f3afe54dcfa71df0b08bb.

## New machine

Use the bit spans and BZh level that discovery already produced.
Charge at most the smaller of 24 times each compressed span (rounded
up to bytes) and one MiB scaled by the candidate level out of nine.
For an apparent one-block stream cap the multiplier at the shipped
first reservation's factor of four. Retain all global limits from
the older arm. Use a single **fallible** zeroed allocation. Workers
own initialized, disjoint slices. Neither extending a Vec by assumption
nor using spare storage as bytes is permitted. A forecast licenses
no access. The exact RLE1 plan and a checked split allocate each slice.

Where the existing unpinned i9 dispatch allows it, use eight workers
for a predicted footprint above one compressed bit per nominal row.
Otherwise use up to ten. Count the main thread, cap workers by
the candidates and the user request. This reuses the two regimes
measured by #3430. The ratio is a scheduling hypothesis. Workloads
do not supply constants to the decoder. Keep production elsewhere.
Any refusal drops speculation before the production call. Validate
the actual block and stream CRCs and the exact chain, including the
end boundary. No row, length, symbol, output or checksum is supplied.

The pressure hypothesis is that candidate-local charges break the
880 MiB and 1 GiB overestimates, and a null result can be recovered.
Check a genuine refused allocation separately. A fallback on any of
the four i9 inputs at the target counts falsifies the corresponding
prediction. The three 80 MiB pressure cases must at least return
correctly at the same 680 MiB address-space limit where stock does.
Keep both the peak and the returned capacity visible. No allocator
tunable, huge-page advice or private spare-prefix writer.

## Checks and budget

* Exact decoded bytes and matching errors against shipped across
  accepted inputs, bzip2 levels, concatenations, false candidates,
  corrupt CRCs, truncation, overlong metadata, RLE1 extremes, tiny
  and empty inputs. Include every count byte, refusal on a too-small
  destination and a late error after completed work. Any mismatch
  or nontermination stops measurement until fixed.
* Test a separate allocation helper with Miri if needed, targeted
  mutation tests and randomized capacities. Demand independent B5
  review before integrating any new unsafe code. No new unsafe in
  the planner, placement or dispatch.
* Paired development comparisons against unchanged decode_parallel,
  the #3430 vector and the bounded linear arm in the same build.
  Time fresh output from resident input to complete API return and
  separately through a consumer of every byte. Include every lookup,
  scan, allocation, failed attempt and fallback. Show CPU and high
  water as well. Force and record the workers on the four-CPU VM
  separately from testing real dispatch. No VM result certifies the
  workstation. Report all runs with matched CPU and compiler, 12 to
  24 shuffled paired rounds after warmup, log ratios with pointwise
  95% t intervals. No exclusions. Use one primary Wikidata ×1, both
  text guards and random. Chronic noise is a reason to report
  uncertainty. The workstation alone can confirm 10T/20T predictions.
* Stop local iteration within five hours with at most three distinct
  structural changes, including one attempt to share the finder and
  decoder workers if the paid costs justify it. Avoid retuning or
  dispatching by file. Test the smallest exact pressure-safe successor
  against stock physically if the physical method survives. A local
  loss specific to serial initialization or a workspace regression
  must be investigated first. Only a fresh prospective registration,
  exact review, CI, release priority, a queue grant and readback can
  establish a transfer. No production or adoption decision here.

### Production refresh, before the second comparison

After the first four-worker comparison, #3468 changed the full-count
4–7 default. Repeat unchanged against the new control on
15b5aaa03f39918cf88b4a2cc1d1e7ae68d8ca7b (src cc0a5166). Use
the same 16 paired rounds and controls, seed 630125. Treat this
comparison as primary on the VM. Do not pool across releases.
