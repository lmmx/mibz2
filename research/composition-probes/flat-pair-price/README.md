# Two flat references through band sealing

**Stop at the paid law.** The 33-byte rule saves 6.405 MB of logical
payload per copy of Wikidata. With the worker's copy width and seal it
takes **1.0943× default and 1.1697× jcc32** the time of the intact
retained-rank worker through seal. The ten-thread i9-10900K ×4
full-decode projections are **100.027 / 101.408 ms** against the
[worker forecast](../../retained-rank-stack/i9/prediction.json) of
**98.552 / 98.646 ms**. No arm meets 95.595 / 95.687 ms. No new
workstation run or production implementation follows.

## Evidence

| Pin | What was fixed |
|---|---|
| [90c711f8](https://github.com/lmmx/mibz2/commit/90c711f875f14a39f96aa0f709f6cbe6b8cb3410) | #3812, `par-fused,worker-kernel-stack,retained-ranks`, OutQ16 |
| [31a59413](https://github.com/lmmx/mibz2/blob/31a59413c85186f56264b61d3a1120a9319de2d2/research/explorations/atlas-hill-climb-2026-12-20/kernels/src/bin/k_b4_hybrid.rs) | Hill-climb D1, N1 and N2 comparators |
| [247224c9](https://github.com/lmmx/mibz2/commit/247224c9d2b88ba635220b1be2a70ec64d4458cc) | [Forecast](forecast.json), scoring rule and budget before implementation |
| [84b78bba](https://github.com/lmmx/mibz2/commit/84b78bba59d138c88dd096cbba8417b9b36455ed) | Kernel, validators and build |
| [a40ffcd0](https://github.com/lmmx/mibz2/commit/a40ffcd0e235d15fd00877bc611dba030c83aee8) | [Scoring lock](results/lock.json), both binaries, machine checks and 233/233 before timing |

The [journal](../../../docs/journal/2026-12-20-decoder-algebra.md)
records the first untimed build, the vector spill correction, the
exact scoring lock and the readback in §§26–31. The only new times are
local, one CPU, one copy of the Open blocks. Wall columns below are
forecasts. D and J use default and jcc32 branch layout.

| Implementation | Local D/J ms | Paired vs ship D/J | #3812 D/J ms | Historical FlatQ D/J ms |
|---|---:|---:|---:|---:|
| ship | 81.736 / 78.542 | 1 / 1 | 98.552 / 98.646 | 94.494 / 94.980 |
| flat | 84.693 / 88.175 | 1.0472 / 1.1639 | 99.291 / 101.314 | 95.233 / 97.648 |
| D1_bm8 | 79.161 / 80.415 | 0.9767 / 1.0393 | 98.188 / 99.286 | 94.130 / 95.620 |
| N1_hybrid32_dag | 84.596 / 85.189 | 1.0574 / 1.1001 | 99.449 / 100.276 | 95.391 / 96.610 |
| N2_hybrid16_dag | 90.670 / 93.049 | 1.0810 / 1.2033 | 99.820 / 101.956 | 95.762 / 98.290 |
| P17 | 93.312 / 92.665 | 1.1369 / 1.2474 | 100.693 / 102.674 | 96.635 / 99.008 |
| **P33** | **87.663 / 89.567** | **1.0943 / 1.1697** | **100.027 / 101.408** | **95.969 / 97.742** |
| P65 | 86.752 / 90.583 | 1.0819 / 1.1787 | 99.833 / 101.555 | 95.775 / 97.889 |
| H17 | 86.803 / 92.372 | 1.0801 / 1.2178 | 99.805 / 102.191 | 95.747 / 98.525 |
| H33 | 83.305 / 83.995 | 0.9985 / 1.0890 | 98.529 / 100.095 | 94.471 / 96.429 |
| H65 | 86.069 / 83.736 | 1.0783 / 1.0679 | 99.776 / 99.752 | 95.718 / 96.086 |

[Every direct comparison](results/comparisons.tsv) pairs within
round, including against each lazy DAG. Reading across the columns of
marginal medians would give different ratios. The measured
[#3786 A1](../rank-gap-streams/results/rust-1.99.1/i9.json) intercept
includes [stopped FlatQ](../../../frontier/deltas/2026-12-20-worker-stack-split-flatq-readback.md).
The history column adds the same signed induction delta to that
intercept only for continuity.

## What the comparison buys

* **Ship** invokes #3812's untouched `induced_rank_edges`. **Flat**
  uses safe links, the original register schedule adapted from the
  hill harness, 16-byte inline copies and the worker's long-word seal.
  Compare P with flat to isolate pairing under the same link accesses.
  The J difference between flat and ship is large. P33/flat is
  1.0681 / 1.0174. Charging only that difference still misses the gate.
* **D1** uses BM8 copies and a D5 tape-side hash. **N1/N2** switch to a
  lazy DAG when either length exceeds 32/16. This changes both the
  flat offset space and seal. The safe iterative flattener initializes
  its writable output span and pays for stack traffic. N1 expands
  59,441 roots and 411,224 leaves. N2 expands 91,008 and 761,473.
  These controls are safe ports at the same induction boundary. The
  earlier hill fixture started with constructed nodes and stopped
  at dictionary codes. It omitted destination assignment.
* **P/H** add [two flat references](tape.rs) in the flat/D1 contexts.
  Two nonempty flat handles with a **combined** length at least the
  cutoff become one 8-byte descriptor. An empty operand forwards its
  partner. A subsequent nonempty join with a pair appends up to four
  slices directly. On the existing bottom-assignment visit a surviving
  pair gets one cached flat copy. All three cutoffs cost more than
  their matched controls in both builds. H33/D1 is 1.0189 / 1.0634.
  The apparent 0.023 ms H33 D gain against ship wins only 11/22 pairs.

[Verified counts](results/verified.tsv) include 2,668,970 eliminations
and 827,858 bands per x1. Ship exposes no tape stop, so its three tape
extent columns use zero for unavailable. The other tape columns include
escape prefixes. At 33 the [logical census](../ordered-lane-settlement/pairs.tsv)
predicts 122,434 new pairs and 38,730 resolutions for 38,945 live
references. Both P33 and H33 confirm the issued count, copy count,
4,332,305 resolved bytes and 26,502,842 total tape bytes including
8 header bytes. The logical payload drops 19.46%. A pair still costs
a decision, table access and bottom checks on 816,102 live nodes.
Table reads/writes add 1,209,000 / 1,289,312 logical bytes and node
reads/writes add 3,264,408 / 155,780. The measured price includes
those costs. The [earlier audit](../ordered-lane-settlement/README.md)
explains why absence at seal does not authorize deleting every write
that supplied an earlier put.

## Measurement and transport

[Instrumentation](instrument.py) makes a private archive. The compact
worker supplies strip headers, counts, tail extent and capacities
from its own Pass 1. No saved sidecar. [Validation](verify.rs) uses a
separate scanner, MTF and stable LF/Psi construction, checks the
primary split, every source, destination, cursor, word and band, and
chases each dictionary back to the full pre-RLE1 bytes, output and
CRC. All arms return the same 209,691,304 output bytes. Every scored
process repeats this check before warmup.

[Default](results/default.asm.txt) and [jcc32](results/jcc32.asm.txt)
record symbol addresses, hashes of complete function bytes and
excerpts of the linked loops. [The checker](disassemble.py) joins
the same build's LTO feature attributes to the executable by symbol
and verifies thresholds, widths, calls, VEX copies and jump alignment
from GNU objdump. No inference of AVX2 permission from a single XMM
or YMM instruction. Ship retains a stack spill on its own XMM path.
All matched arms keep the inline pair copies in registers.

[Each timed call](pair_price.rs) starts after refreshing the strip
header and worker storage. Pay reset, retained construction, all
elimination, tags, metadata, assignment, hashing, compression into
the final dictionary, band destinations and cursors. One warm worker.
On CPU 2 run two unscored warmups and 22 complete sweeps per arm
and build. Rotate the first block by 37. Each arm occupies each slot
twice and every ordered adjacency occurs twice. Keep all 484 rows
in [default](results/default.tsv) and [jcc32](results/jcc32.tsv).
The machine is shared and the dispersion is substantial. P33's
ordered ratios 6–17 are 1.044–1.168 D and 1.096–1.246 J, with a
maximum of 2.438 J. No fine ordering or hardware cause is inferred.

[price.py](price.py) takes the median paired ratio against ship and
applies it **once** to the [frozen](forecast.py) per-build proxy for
construction, elimination and sealing, 150.406 / 156.545 CPU ms ×4.
The substage allocation is a proportional model. Only their sum is
timed. [plan.py](../../cost-map/plan.py) prices signed changes at the
ten-thread slope and groups all three as induction. It attenuates
net savings across multiple stages by 0.1641. Here no combined paid
saving remains. Non-Open work stays at the parent's intercept.
[Prices](results/prices.json) include the alternative span, raw local
delta ×4 and matched-control projections. All miss the real gate.

[The algebra](../decoder-algebra/README.md) charges the two physical
prices of the proved law and re-extracts all contexts. No new law
is asserted for the N controls.

## Reproduce

To verify the archived measurements, proofs and ranking without retiming,
use the [algebra commands](../decoder-algebra/README.md#reproduce).
For a fresh local run use Rust 1.99.1, Linux x86-64 with AVX2 and CPU 2
available, GNU binutils and Python 3.11+. Use a fresh output directory.
The build and corpus pins must be available as git objects.

```sh
set -euo pipefail
p=research/composition-probes/flat-pair-price
w=target/flat-pair-price
pin=a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
mkdir -p "$w"
git cat-file -e "$pin^{commit}" 2>/dev/null || git fetch --no-tags origin "$pin"
git archive "$pin" windows/wikidata-20261019 | tar -x -C "$w"
python3 bench/cells-gap/corpus.py bench/wikidata.json "$w/windows/wikidata-20261019" "$w/wikidata.bz2"
"$p/build.sh"
python3 "$p/bench.py" preflight "$w/wikidata.bz2" "$w/fresh"
diff -u "$p/results/verified.tsv" "$w/fresh/verified.tsv"
python3 "$p/bench.py" measure "$w/wikidata.bz2" "$w/fresh"
python3 "$p/price.py" "$w/fresh" > "$w/fresh/prices.json"
```
