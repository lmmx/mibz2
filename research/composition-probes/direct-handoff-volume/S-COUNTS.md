# S, first local readback

26 December 2026. See [the frozen rule](S-RULE.md), [boundary](S-HARNESS.md)
and [first prices](PRICES.md). This is a one-worker mechanism screen.
**Change in 10-thread i9 wall time is unknown.** All four charged work
ratios meet the filter. No reserve search variant. Public and library
checks and the uninstrumented binary review are separate requirements.

## Block contract

Each of the four builds agreed on 6,166 block checks. This count includes
a repeated prefix and the four copies in the main benchmark. The
instrument checked every decoded byte against independent libbzip2 data.
It also matched plans, stream and block checksums, and every packed link,
AA field and start under test. All the per-block stable columns matched
between arms. Every column including the operation counts matched between
layouts within each arm. [Input hashes](results-S/manifest.txt) and
[block summary and record hashes](results-S/blocks.txt) cover every file.

| input | blocks | changed | links checked | AA / bands | endpoint reads / original |
|---|---:|---:|---:|---:|---:|
| Wikidata | 431 | 232 | 26,368,392 | 5.06% | 11.95% |
| ×4 | 1,724 | 928 | 105,473,568 | 5.06% | 11.95% |
| distinct | 3,532 | 2,928 | 592,432,912 | 4.11% | 8.95% |
| first 256 distinct | 256 | 193 | 39,082,535 | 4.00% | 9.04% |
| six controls | 223 | 0 | none on this path | — | — |

Wikidata reaches exactly 232/233 full blocks as predicted. The list
fraction lies in 4–7% on ×1 and both read fractions beat the 30% and 45%
limits. Ordinary block 270 goes through the prior program path. In ×4 the
four such calls retain a projected 0.0399 ms of wiring. The 792 small
blocks produce 35,568 bytes, 32,388 Huffman symbols and no ranks wiring.
They receive no credit. Across the 928 eligible blocks the certificate
checked 75,208 bands crossing a chunk and 53,356 crossing a 16-bit
boundary. No failures were excluded.

## Whole bracket

The [counts](results-S/counts.txt) include the wrapper, dispatch,
ordinary queue refills, vector or portable writer, all searches and
metadata. D means default, J means JCC32. Ratios are trial over control.
The last column divides the new search and list cost by the saving before
that cost, all in the frozen `Ir + 12 × Bcm` units.

| file | build | control Ir | trial Ir | Ir | Bcm | charged | search / gross |
|---|---|---:|---:|---:|---:|---:|---:|
| Wikidata | D | 100,627,154 | 72,206,222 | .7176 | .7141 | .7171 | .1548 |
| Wikidata | J | 105,083,605 | 73,422,058 | .6987 | .7066 | .6998 | .1460 |
| distinct 256 | D | 134,445,133 | 94,324,433 | .7016 | .7768 | .7116 | .1076 |
| distinct 256 | J | 140,423,566 | 95,692,586 | .6815 | .7642 | .6922 | .1007 |

**Forecast misses.** Instructions exceeded 0.65 of control by 3.1 to
6.8 percentage points. Simulated conditional misses were 2.3 to 9.3
points lower than 0.80. All four stayed within 0.52–0.78 and 0.55–1.05,
respectively. A ratio of counts of misses is distinct from the fraction
of branches predicted incorrectly, which goes up as many easy branches
disappear. None measures an i9 predictor. For instance, the D Wikidata
control has 12,633,675 conditional branches and 1,373,178 misses, versus
7,398,941 branches and 980,635 misses.

The calls entering the collection region match 232 and 193.
There is one extra AA edge traversal recorded in each control below the
dispatcher, consistent with the ordinary full block while collection
is disabled. The inclusive boundary events equal the whole file's
collected totals and log. Only the expected writer contributes events
in each arm. [Default](results-S/assembly-profile-default.txt) and
[JCC32](results-S/assembly-profile-jcc32.txt) have the same opcodes
per build in each writer, the dispatcher, front, bitmaps, plan, chase and
spelling. The wrapper changes and S adds the recovery. The AVX2 writer
has three `vpmaskmovd` and 15 `vpmovzxwd` instructions in D. The plain
writer and the portable AA writer both exist in both arms.

The first D shell launcher reported status 1 after all four successful
collections. Reproduced without measurement with `set -e` and an
explicit `exit 0` in this login shell, also with zero wait statuses for
both jobs. The same command in a non-login shell returns 0. Rechecked
all four raw outputs by `cmp`, counters, traces, routes and identities
independently. No resampling. J used the Python launcher.

## Charge and what to test next

×4 partition probes numbered 347,280, or 374 per reached block instead
of 400. There were 167,308 records. The charged search price is 0.3813 ms
vs 0.3969 ms forecast. Against the original 1.7215 ms gross proxy, the
overlap-adjusted prediction becomes 124.6472 ms, within 0.02 ms of the
paper forecast. A deliberately heavy price for all 780,380 reads, plus
records and starts, costs 0.6411 ms for 124.8644 ms projected. These
calculations keep the original per-reached-block gross and therefore
cannot establish the true vector advantage or the cost of rereading
scattered destinations. The projected gross advantage is the main
uncertainty. No saving attributed to page faults.

The reserve rule did not trigger on either layout or corpus. Continue
with the independent within-call worker reuse candidate T. The one S
workstation attempt requires the remaining correctness gates, a frozen
registration, independent review and exact CI.
