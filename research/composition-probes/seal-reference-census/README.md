# Can a reference memo pay for deferred induction?

**STOP.** Within a block, only 1,139 of 106,866 long band lookups
repeat the same reference including its appended byte (1.07%). They
account for 35,484 of 10,244,526 bytes. A 16-band window covers every
one. Even giving away the window and the much larger benefit of shared
handles misses both parents. No candidate for factorial composition.

## Census before pricing

[Contract](contract.md) at f6b6d12c4, [full counts](counts.tsv).
From the repo root with Rust 1.99.1, AVX2 and CPU 2 available, run
`bash research/composition-probes/seal-reference-census/run.sh /path/to/wikidata.bz2`.
Use the windows in the bench-data branch and bench/wikidata.py.
The script checks SHA-256, creates private archives under target/seal-reference,
runs only verification and census, then regenerates the three TSVs.
The raw TRACE lines there contain block ID, arm, scope, issue count,
four vectors (counts, bytes, work, gaps). No timing of observers.

The [worker probe](../flat-pair-price/) recovers actual pair IDs before
bottom assignment erases them by mapping each fresh materialization back
to its slot. The hook reads the final dictionary value at band emission.
The eager control shares the worker's tape representation. All 11 arms
including the intact worker passed 233/233 stable LF, band, destination,
output and CRC checks. The entire original verified.tsv reproduces.
Atlas at [d0593bd3](https://github.com/lmmx/mibz2/blob/d0593bd3e77b4b71c695989356c4d8e2db255773/src/open/endpoint/out_scratch_flat.rs#L1179)
visits the same top list in ascending byte order and wires immediately.

Each row partitions the stream in its block. **a** repeats the same
packed flat span or descriptor ID plus final byte. **b** has equal full
bytes through another reference. **c** has new bytes. **shared** is
the subset of b caught by recursively interning ordered child handles
at every nonempty join, canonical literals, empty forwarding, same suffix.
There are 1,647,746 such joins in this trace, agreeing with
[flat_puts](../ordered-lane-settlement/pairs.tsv). No associative
normalization. Exact byte equality is an offline oracle only. Each deferred
row filters events after classification against the entire stream.
The last column gives p50/p95/max distance in bands, including short ones.

| Stream ×1 | n | a | b | c | shared | gap |
|---|---:|---:|---:|---:|---:|---:|
| All long, every P/H/N and eager | 106866 | 1139 | 41449 | 64278 | 41447 | 2/6/13 |
| P17, H17 roots | 52214 | 179 | 21545 | 30490 | 21544 | 1/2/4 |
| P33, H33 roots | 38945 | 215 | 17124 | 21606 | 17123 | 3/7/13 |
| P65, H65 roots | 19088 | 22 | 5714 | 13352 | 5714 | 2/2/2 |
| N1 roots | 59441 | 196 | 21724 | 37521 | 21723 | 3/7/13 |
| N2 roots | 91008 | 959 | 33508 | 56541 | 33506 | 2/6/13 |
| L13 original simulated roots | 4989 | 3563 | 26 | 1400 | 25 | 2/3/216 |

The `-fields` alternative keys by the two **raw** child references
plus suffix, even across independently issued slots. It finds 623,
892, 76, 965 and 2,081 exact deferred repeats respectively for
17/33/65/N1/N2. The observer can recover both fields before overwrite.
Keeping them available in a kernel would cost space. Ordinary flat words
have only a span. Their fields rows are hypothetical. Of the 1,139
actual repeats, 1,026 fall within four bands and 1,133 within eight.
A 16-slot recent window at 8 bytes per entry is 128 B before validity
metadata. A 4-byte code per tape byte at 313,398 bytes is already
1.25 MB per worker before suffix validation and reset. Even a direct
N2 table needs up to 2,104 entries. Neither earns its probes.

P33 already pays **38,730** bottom copies (4,332,305 bytes) for
38,945 band requests. Its 215 code hits occur *after* that cache.
At 17 and 65 one extra band arises from a node split by the appended
byte boundary. Hence 52,214 and 19,088 versus 52,213 and 19,087
bottom node visits. Pairs discharged inside elimination have no final
code at that point. N's `units_*` give descendant leaf visits charged to
each root. N1 hits save 591 of 411,224 visits and N2 saves 2,386 of
761,473. Subtrees inside other roots cannot reuse a suffixed code.

### Nested references

Replay [#3813 Chain 2](../../explorations/mathematical-sourcing-2026-12-20/harness/src/main.rs)
in kept-row order. The key is a length-delimited inline descriptor
of up to eight nonzero u16 token IDs or a fresh overflow span. Each
walk partitions the 26,567,581 level-one visits with the other walks
in that subset. Inline identity assumes those packed bits are already
available. Overflow has **zero** exact repeats. Shared handles intern
(prefix, token). Gaps below count level-two requests.

| Expanded bytes | a | b | c | shared | gap | overflow b / c |
|---|---:|---:|---:|---:|---:|---:|
| quote | 1760064 | 218167 | 709667 | 196329 | 1/1/7029 | 199733 / 499105 |
| top 1 | 1759568 | 218145 | 711328 | 196312 | 1/1/7029 | 199716 / 500909 |
| top 4 | 4819613 | 241567 | 1752603 | 208555 | 1/1/9058 | 211186 / 477148 |
| top 16 | 18114153 | 58518 | 715353 | 28178 | 1/1/16388 | 28416 / 23131 |

These are the `-bytes` rows. Unsuffixed rows compare the token strings
that the actual L2 dictionary interns. The same bytes can have different
token boundaries. For quote, 731,505 distinct token strings expand to
709,667 byte strings. The `-tree` rows instead use a raw (parent, token)
descriptor, with a common empty prefix and separately allocated nonempty
parents on disjoint walks. A last-descriptor register captures over 96%
of inline hits on each subset. Direct indexing by overflow offset buys none.

### Big leaps

[Original harness](../../explorations/big-leaps-2026-12-20/harness/src/main.rs)
reproduces the archived JSON byte for byte. L08/R prices splices,
L12/R prices selection, splices and eager concatenations. They define
**no deferred seal stream** and have no separately removable resolution
charge. Their unchanged Open long reference is the first row above.
The altered constructors were cost proposals, with no emitted band trace.

L13's simplified loop pushes unsuffixed SLP IDs, so the census expands
exactly those roots iteratively. Its gap unit is a root request.
`eval_steps` returns the stored traversal count again on a memo hit.
Of 327,998 billed operations, 243,956 are on repeated IDs. Removing
that entire accounting artifact is generous. The simulation overcounts
puts (7,880,340) and its 4,989 roots do not represent the exact worker.
L13-R has a 120,000-op forecast only. For exact elimination, every
nonempty concat gets a fresh ID and empty operands forward. Relabeling
flat offsets by these IDs preserves identity, so use the long row for
the corrected SLP and hybrid, including the final byte. Even replacing
the original puts by 1,647,746 and making all DFS free leaves
14 × 1.647746 + 18 − 78.81 = −37.74 CPU ms on the old model,
short of the 37.97 needed there. The worker's smaller elimination
bill further reduces that ceiling.

## Break-even and memo price

[prices.tsv](prices.tsv) covers all long lookups, both builds, both
parents and the original planner baseline for the other families.
[roots.tsv](roots.tsv) restricts probes to deferred roots, with both
ID and raw-field keys. All costs except explicitly marked ns and wall
times are **active CPU ms ×4**. For parent wall P, gross candidate
delta D including resolution R, and retained fraction f of a net win,

    needed_cpu = D + .03 P / (.104 f)
    cap        = R − needed_cpu
    memo_R     = R − credit for a + 4e−6 × requests × probe_ns

The test is memo_R ≤ cap. A negative cap needs savings elsewhere
even at zero resolution. Wall adds .104 times the revised delta,
multiplying only net savings by f. Use f = 1 for induction alone
as in algebra §29, and .8359 for composed changes as in the two
source models. With one affected stage the signed delta includes all
construction through seal and holds all downstream work fixed.
The more generous single-stage test also rejects L13-R with a memo.

Default projections, Wikidata ×4, 10T par_fused. Each cell gives
**needed CPU reduction / modeled cap / memo wall ms**. P/H/N here
use all long lookups. Gates are 95.59544 and 94.64290 ms.

| Arm | Retained 98.552 | Atlas 97.570 |
|---|---:|---:|
| P17 | 49.02 / −41.24 / 100.729 | 54.26 / −47.31 / 100.323 |
| P33 | 42.62 / −34.84 / 100.063 | 47.20 / −40.25 / 99.589 |
| P65 | 40.75 / −32.97 / 99.869 | 45.47 / −38.52 / 99.409 |
| H17 | 40.47 / −32.69 / 99.841 | 42.42 / −35.46 / 99.091 |
| H33 | 28.20 / −20.42 / 98.565 | 30.92 / −23.96 / 97.895 |
| H65 | 40.20 / −32.42 / 99.812 | 40.72 / −33.76 / 98.914 |
| N1 | 37.06 / −9.54 / 99.482 | 35.85 / −9.16 / 98.405 |
| N2 | 40.62 / +3.71 / 99.844 | 48.68 / −5.18 / 99.730 |
| L2 quote paid | 441.24 / −251.05 / 142.022 | 440.90 / −250.71 / 141.040 |
| L2 quote minimum | 126.41 / −116.08 / 109.280 | 126.07 / −115.74 / 108.298 |
| L08 | 275.43 / −275.43 / 123.660 | 277.94 / −277.94 / 122.974 |
| L08-R | 42.94 / −42.94 / 99.481 | 43.42 / −43.42 / 98.584 |
| L12 | 127.81 / −127.81 / 108.308 | 127.48 / −127.48 / 107.326 |
| L12-R | 43.49 / −43.49 / 99.538 | 43.16 / −43.16 / 98.556 |
| L13 | 108.14 / −92.39 / 105.046 | 114.71 / −98.96 / 104.782 |
| L13-R | 9.78 / −4.02 / 96.477 | 12.45 / −6.69 / 95.757 |

### What the measurements identify

* [Paired through-seal prices](../flat-pair-price/results/prices.json)
  identify D and therefore the **required reduction**, without isolating
  R. Keep #3812's forecast as specified. For the
  [Atlas forecast](https://github.com/lmmx/mibz2/blob/d0593bd3e77b4b71c695989356c4d8e2db255773/research/explorations/atlas-hill-climb-2026-12-20/i9/prediction.json),
  multiply the §29 span by D1/ship and then by (arm/D1 − 1) using
  paired medians. This transfers the differential while holding D9
  and fused wiring fixed. No additional BM8, hashing or band-removal
  benefit. P includes its copy-first seal. The separate Round 5 rows
  transport the original narrower N1/N2 vs D1 deltas of +23.69/+50.85
  CPU ms directly, requiring 51.84/79.00 ms off on Atlas. These
  transfers and J sensitivities are forecasts. No fused arm was timed.
* To estimate R allocate seal in proportion to the
  [induction regression](../../../docs/site/stages/induction.md)
  weights 20.0 per band and 39.6 extra per long band. Use the §26
  38.219 ms seal proxy, assigning the entire Atlas D5 4.06 ms saving
  to seal to avoid double counting. That gives 18.20/16.27 ns extra
  per long lookup. N adds an intentionally high 12 ns per leaf from
  L13's DFS prior. This is a sensitivity, not an isolated timer.
  Roots-only P/H includes 7 ns per distinct bottom copy from §26
  in both R and memo_R. None is deducted for later code hits.
* Assume 1 ns total per probe including maintenance, optimistic for
  a 16-entry search. Even the ordinary worker's **free** hit credit
  supports only 0.194 ns per lookup. `free_hits` sets probes to zero.
  `shared_wall` adds 4 ns per issue (the §26 reuse prior as a proxy)
  and gives full additional credit for the shared subset. Hash-consing
  1,647,746 joins alone costs 26.36 CPU ms, excluding table resets
  and capacity misses. `free_shared` waives both issue and probe costs,
  bounding this design under the assumed hit prices. `zero_R` is a
  different counterfactual erasing **all misses and first occurrences**.
  Only N2 retained default can afford positive R in this model. Even
  restricting resolution to its 91,008 roots requires ≤2.558 ms
  (7.03 ns/root), versus 43.356 ms with ID reuse. Raw fields save
  0.489 ms before probing, against 40.618 ms required. The free
  shared all-long forecast of 98.293 ms still misses. Even doubling
  the estimated benefit of all shared hits cannot bridge that gap.
* [Chain 2](../../explorations/mathematical-sourcing-2026-12-20/first_bridge_price.py)
  preserves dict1 emission. Replace the 147.745 ms chase credit by
  the worker's 118.20 ms. Keep the 1.33/1.39 ns hop and 0.52/0.25 ns
  paid/minimum token read. Both the paid 65 ns per distinct string
  and minimum 0.15 ns per distinct token position already deduplicate.
  A memo of an existing code saves **none** of those first writes.
  The source prices no separate repeated-content probe. We add
  1 ns per request and report zero-cost sensitivity. Even erasing
  the whole dictionary leaves 1.50 ns × 26,567,581 × 4 = 159.41 ms
  of minimum classification. Quote's entire C2 budget at 3% is only
  43.32 ms on retained, 43.66 ms on Atlas (68.90 on the old planner).
  Ref-Tree has no independently priced faster bill. Giving it the
  inline minimum and free dictionary also fails.
* [Big-leaps prices](../../explorations/big-leaps-2026-12-20/results/)
  retain their original constructor costs. Scale L08 and L13 credits
  to remaining elimination and seal, including Atlas D1 and D5.
  Scale L12 and half-cut L12-R consumer savings by the ratio of
  wiring + chase + 0.55 spelling using the Atlas journal's worker
  31.26/118.20/151.78 ms. L13-R allocates 120k operations uniformly
  over exact long roots. The J extrapolations hold unavailable source
  prices at default. Source rows reproduce the original 110.040 ms
  planner basis. None of the modeled values is a new i9 measurement.
