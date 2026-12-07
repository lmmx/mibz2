# Which phase must change for the new transport products to pay?

The transport and endpoint results move the bottleneck in different directions.
Backward-gather `v6b` needs a cheaper consumer as well as cheaper construction to
beat the shipped inversion control in these measurements. Band-native `v5` needs
a cheaper constructor as well as a cheaper consumer. Endpoint `v4d` still needs
less propagation work even if its other phases become free. These are conditional
screens for the existing investigations, not impossibility theorems or new gates.

## Scope and evidence

This is one bounded cold synthesis (30-minute analysis budget, no benchmark runs)
of the new transport-geometry result and the endpoint-induction result it draws
on, against the earlier paid-gap-locus and capacity-bound syntheses. Source
checkout: `37d5cfbd`; transport implementation `ae6d2cc9ce4c1eb85eb15f60d3e5fef08e48f573`,
endpoint implementation `083eac9aaaa2cd73bd458c41ec2cb209e15284d5`.

`verify.py` checks both complete data manifests (25 transport and 37 endpoint
files), independently parses 1,372 archived rows, and writes 24 phase comparisons
to `summary.json`. It reads the complete baseline/native confirmation files,
excluding the explicitly partial transport run and previous VOID attempts. The
endpoint baseline EVICT64 cell remains UNRESOLVED and is reported separately.
All measurements retain their Haswell VM, build, corpus, cache and seven-repeat
identity. No values are compared across the two experiments.

The calculation deletes one or more measured phases while holding the remaining
phase and the control fixed. It reports median phase / median control total and
`min(phase) - max(control total)`. The latter is positive only when every archived
candidate phase observation exceeds every archived control total observation.
This is a descriptive range comparison, not a confidence interval. A real change
can alter cache state, layout, allocation, overlap and the cost of the remaining
phase; such a change escapes this fixed-cost screen and needs a paid comparison.

## Three different residual costs

| Product and hypothetical free work | Remaining phase / matching control total | Range evidence |
|---|---|---|
| Transport `v6b_lf2_runopt_8lane`, all construction free | E is 1.0009–1.2724x Segmented on 12 dense cells; 1.0891–1.1461x OpenCells on four Wikidata cells | All 16 median gaps positive; only 6/16 strictly separated ranges (3/4 Wikidata) |
| Transport `v5_band_native_k8`, all consumption free | C is 5.0140–5.2669x OpenCells on four Wikidata cells | All four separated; even minimum C exceeds maximum control by 1,362–1,438 ms |
| Endpoint `v4d_endpoint_direct7`, discovery, table, padding and emission free | Propagation is 1.3667–1.4485x its standalone forward four-lane control in three VALID cells | All three separated, by 62–126 ms; baseline EVICT64 stays UNRESOLVED |

The narrow numerical margins on some dense `v6b` cells must not be promoted to a
robust loss: timer quantization and overlapping ranges remain visible. The
stronger conclusion is that the archived central estimates supply no positive
production-control budget for construction while this consumer stays unchanged.
The same data show `v6b` already beating the matched eight-lane LF control on
Wikidata. Those facts coexist because the production OpenCells control is much
cheaper than that LF control. Tiling a constructor can be valuable for the latter
comparison without establishing a path past the former.

For `v5`, eliminating the directory lookup entirely still leaves construction
about five times the OpenCells inversion budget. The next move-pointer consumer
can establish a reusable operation or a better representation; replacing only
that consumer cannot establish paid parity under unchanged construction. The
run-space composition investigations that also avoid or restructure construction
are materially different and are not ruled out.

For endpoint induction, the new 32–34% construction improvement is real within
its receipt's valid cells. It does not yet reverse the earlier paid-gap result:
propagation alone remains above the experiment's entire control. Discovery/table
fusion complements a propagation change; it cannot replace one. This comparison
uses the endpoint experiment's own standalone control, not transport's shipped
OpenCells control, and the ratios must not be multiplied or combined.

## Source-level contract checks

In transport `src/main.rs::run_arm_once`, `ctrl_mibz2_segmented` and
`ctrl_mibz2_open` time the complete `invert` call in `e_ns` and leave `c_ns` zero.
Thus zero reported C means the harness did not split construction from emission;
it does **not** mean these controls perform no construction. Their CE is the
appropriate total inversion comparator for the phase screen above.

The same routine sums `persist_sum` over blocks but takes a maximum for
`peak_scratch_max`. The receipt's 120 MB versus 418 MB persistent-byte comparison
is aggregate representation storage across the corpus, not measured concurrent
RSS. It cannot replace a whole-decoder memory check. The conditional phase screen
does not rely on it.

The transport receipt attributes the gather cost to 256 streams and the L1 dTLB.
The archived timings and source establish a plausible locality mechanism, but
this audit adds no PMU evidence or controlled page-layout intervention establishing
that attribution. Likewise, the measured depth-3 variant loses to depth 2; these
two implementations do not prove a universal optimal depth for all backward-gather
constructions. Preserve both as scoped observations when forming a rescue.

## Use in current work

Existing constructor and decoder-composition investigations can carry the
appropriate residual phase into their first paid comparison: change both C and E
where the product requires it, keep the matching backend/control identity, and
measure the changed cost rather than assuming an old phase survives unchanged.
No extra claim, workstation run, catalogue import or production verdict follows
from this audit. Frozen strict failures and UNRESOLVED cells remain unchanged.

Reproduce from repository root:

```bash
python3 docs/notebook/2026-12-02-transport-paid-contract/verify.py --check
```

Sources: `frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md`,
`frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md`, their
linked code and raw manifests; `docs/notebook/2026-12-02-paid-gap-locus/`;
`docs/notebook/2026-12-02-capacity-bound-contract/`; current `frontier/DECODER.md`
and `frontier/surface.tsv` (historical local-lever context, not paired evidence).
