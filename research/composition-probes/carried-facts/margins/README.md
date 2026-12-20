# What would the two observed handoffs have to save?

A post-trial sensitivity calculation using the existing trials only.
No additional candidate, timing, adoption, physical request or change
to either decision. Keep the thresholds and controls fixed. All prices
remain scenario prices. Do not use this calculation to revise the
frozen ratios.

* **W1.** At the registered default ratio, how much must disappear
  to reach 0.99? Apply the paired ratio to the observed control arm
  median. Keep that estimator throughout. Translate paid terms using
  the frozen planner. Remove ticket issue, all per-ticket epoch work
  and reloads, then separately the variable loop exits. Grant both
  deletions together and calculate the remaining issue allowance.
  Compare this with the sequential issue microkernel, even before
  allowing for bins or clipping. Show the sensitivity to recovering
  all or part of the unexplained difference between the model and
  the i9. Keep the aligned result separate. A change in layout can
  change the residual. No physical attribution from these scenarios.
* **R1.** Reproduce actual grants with a direct calculation of the
  interior bounds and the first quartet, independent of the vector
  test. Compare integer traces to Lean including real small members.
  Then reconcile both layout transcripts and every actual full-panel
  skip on the existing untimed R1 overlay. Charge only the observed
  coverage at the original per-byte difference. Grant all per-visit
  work for free, then grant even the dictionary for free. Compare
  the residual allowance per LONG with the measured ordinary ticket
  price and the training attribution. Use the split worker measured
  in #3786 as in the expanded ranking. There was no R1 i9 treatment.

The sensitivity axes are deletions of costs in the existing code.
They do not establish a lower bound on an unrelated representation.
A positive residual allowance would still require an actual producer.
The held panel is used for accounting only, never for fitting new
unit prices. This work is inside the carried-facts investigation budget.

## Reproduce the check

Use the pinned Rust 1.99.1 and the built Lean library. Set `work` to a
fresh temporary directory outside the checkout. Use a logical CPU on
the local machine with AVX2 and PCLMULQDQ. These commands collect
counts and rescore published prices. They collect no new timing samples.

```sh
dir=research/composition-probes/carried-facts
python3 -B "$dir/extension/observe.py" "$work/count" --full
python3 -B "$dir/margins/coverage.py" "$work/cover" "$work/count" --cpu 2 --check
python3 -B "$dir/margins/residuals.py" --check
```

The second command exports the same source at
`6efb039ecb2ed8d5ecc57b51a078aac3f16a36de` and attaches the safe
[observer](audit.rs) to the scoped R1 overlay. The diagnostic ends
after the check pass. A LONG occurrence supplies its actual unsettled
base and two endpoints. The [scalar count](count.rs) tests the margins
of each aligned group independently. At each vector call it scans
*unmasked* windows of four bytes for the first equality run. A run at
byte i stops the filter before group b if i + 3 ≤ 64b. This includes
a quartet ending on byte 64b, which was readable in the preceding
iteration. The first vector is a mandatory prologue. The body count
can be zero. The [Lean definitions and proof](../../../lean-bwt/LeanBwt/CertifiedInterior.lean)
give the seam condition, masking equivalence and the same count
using a filter on group numbers. This comparison checks reached loop
iterations and useful grants, independently of whether a different
CRC implementation could exploit the same information.

Seventeen small compressed members cover no-hit, hit, short and long
word cases. Six use a repeated 83, 139 or 270 byte word with numeric
prefixes and optional runs of spaces. They force actual grants and
unused grants. The Rust and Lean checks compare the same 19,426 member
events plus 1,872 generated cases. There are 22,976 integer fields.
The combined trace has SHA-256
`7b77ed3d3dedbe0d89effe69ba9b046bd27ba896033cf95f3edab4cbce122322`.
Both builds grant 3,535 and use 2,275 groups on the members.

On [all 431 blocks](coverage.tsv) the two builds must agree byte for
byte with each other and with the stored table. Each visit is checked
against the actual grants created. Each vector call is checked against
its actual body executions and skips. The visit and byte counts must
also agree with the original census, the Python bz2 reference, the
saved kernel transcripts and the stored block CRCs as applicable.
Non-Open blocks have zero activity. A group that never reaches the
filter earns no credit.

The original census expects a successful direct tour once it sees
the split graph. Exploring additional small members exposed a valid
exception outside the measured set. One 82,573-byte member had
17,718 retained rows and required 167 × 512 bytes for page setup.
The decoder refused the page layout and decoded correctly via its
fallback. The census rejected the unconsumed codes. Keep that check
strict. Do not count a fallback as a completed tour or use it to
estimate an operation price.

The separate [capacity test](refusal.rs) shortens each of the six
new members to 48,000 output bytes and follows it with the original.
On both layouts and both arms, the builder completed on every member.
Page setup declined all six short inputs. Each subsequent full input
used the fused path on the same scratch. The test verifies the graphs,
bytes, block CRCs, absence of visits and mask reads on the short path,
and positive grant counts after reuse. No fallback enters the ledger.

## Price sensitivity

[The calculator](residuals.py) applies deltas in single-copy core-ns to
the measured anchors via `CostPlanner.predict`. For W1, preserve the
difference between the actual paired change and the original C.16
operation estimate. A variant with a positive distance to its gate
must eliminate that distance through some other mechanism. Show
the fraction of this modeled difference needed, and a case with the
whole difference removed. C.18 instead tests the *transfer* prediction,
which uses the observed kernel ratio. The two have different bases.

For R1 the unit is the existing fused-settlement byte price less the
CRC-only byte price. Do not charge a vector reduction twice or give
credit for skipping the CRC itself. Applying that saving to every
useful group is optimistic. The dictionary charge uses the same byte
difference as the original offer. A standard sequential ticket is a
comparison point, not a lower bound for an arbitrary marker.

The [results](residuals.json) also give the scale of the remaining
shortfall. The last panel sums the positive parts of individual paid
gains in each set. It retains incompatible and overlapping opportunities
to show the total size of the effects in the table. It is neither a
composed forecast nor a bound on possible gains from interactions.
Never transfer the individual gains to the retained-rank arm.
