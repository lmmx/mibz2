# Fewer first returns with ordered literal layers

**STOP.** The packed representation cut 27.06% of visits but missed the
[whole-call screen](#whole-fresh-calls) in both builds.

A study of fresh `decode_parallel` from `c62ca639ea2f04778674b1b8b3c06f4d1f67ef05`.
All decoder changes live in disposable exports. The implementation is in
[whole](whole/), with pre-data decisions in [REGISTER.md](REGISTER.md).

## What must cross the boundary?

A block is required to emit the marked inverse, expand RLE1 and check its
length and CRC. Visiting a particular number of retained rows is a cost of
the representation. Suppose the existing construction gives a permutation
π on m source commands. From x it would spell L(x) then move to π(x). A
whole new class of labels is available without changing the thin queues,
the choice of section, any thick word, the order of the original commands
or the address width. Put the literal commands in layers and read several
at a time. The hypothesis is that we can discover those sequences *while
making the links*, for less than the removed visits cost.

The preceding [radix experiment](../../permutation-constructor-probes/radix-inline-wire/README.md)
selected a subset of suffix codes. The [two-colour experiment](../../../docs/journal/2026-12-22-psi-closure-decay.md)
bought membership with separate information. Here the suffix address and
word of **every** strictly earlier layer can be selected together by a
single unsigned comparison. A missed comparison already has the correct
address. Both earlier stops stand.

## Work identities

Give nonliterals and inactive literals layer zero. Let A be the pinned
sources including the primary row. Write t(x) for a source's layer. Let
W[a,b] count original literal-to-literal arrows with letters a,b and
destination outside A. Count *every* literal source of letter a in N[a],
including those that a higher layer will consume. The oracle needs only
this matrix and these counts. It permits arbitrarily many offline queries
on a training set.

```text
take(x)     = π(x) ∉ A and t(x) > t(π(x)) > 0
D           = Σ W[a,b] [t(a) > t(b) > 0]
Q           = Σ N[a] [t(a) > 1]
visible(x)  = ¬take(π⁻¹(x))
V           = m − D
```

D counts deleted visits. Q counts indirect reads in the constructor.
Since π is bijective, exactly one edge can hide each command. Strict
descent bounds a word by max(1,t(x)) original commands and leaves a head
in every cycle. In increasing layer order store the result (word, jump)
of x as L(x) prepended to the stored result of π(x) on a take, and
(L(x),π(x)) otherwise. From a head this is exactly the old stream up to
the next head. Every prefix of the marked stream is preserved, including
on a short cycle. A decoder with a one-lap admission check must still
verify that lap. Equality of V with the planned count alone is insufficient.

[Fence.lean](Fence.lean) proves the count, the path bound, visibility of
pins and the one-step spelling theorem for arbitrary command words. It
relates the count to `LeanBwt.Cost` on a represented single cycle.
`cost_partition` still needs the constructor to supply the actual successor
permutation. `live_step` takes the local equation as a hypothesis. These
lemmas do not verify the Rust implementation. [book.rs](book.rs) checks the
equation by reading the original unmodified arrows, following each path
independently, comparing *all* packed results and checking coverage on every
admitted calibration block.

For opaque commands H0 and live literal words of each length Hj the tests
also require

```text
m = H0 + H1 + 2H2 + 3H3 + 4H4
V = H0 + H1 +  H2 +  H3 +  H4
D =             H2 + 2H3 + 3H4.
```

In particular adding the lengths of all *stored* words would count the
same suffix more than once. The storage remains m slots. Construction,
the old queue boundary, band work and the working set stay in the budget.

### Why one minimum works

Start with a closed prefix of s code slots. Reserve the otherwise unused
slot s as a threshold. For each new letter d of the next layer give it a
base offset B. After adding B, old eligible codes become the corresponding
d-prefixed words and s becomes the singleton d. All codes assigned in
this layer are strictly above s. A layer of k letters transforms the slot
count to s + [s>0] + k(s+1), carrying along every hole. The first layer
uses no indirect reads. If R = 2^bits and the original destination is v,

```text
packed[x] = B·R + min_unsigned(packed[v], fence·R + v).
```

The payload for a successful prepend is the suffix's *new* successor.
On failure the payload must be v. Equal code fields would let the smaller
payload win. With a hole, `min_add` proves the correct choice. `missing_gap`
exhibits the alias that breaks the formula without a hole. Thresholds and
pre-existing literal codes in the integrated layout include a 256 offset.
Newly written entries of the same layer, including those of the same
batch, are ineligible. Layer-zero commands are written last. Keep each of
the 96 pins masked between layers and restore all their values at the end.
This removes a branch on every source.

The [constructor](whole/wire.rs) reads actual 16-bit OutQ fragments.
For an epoch of width 65,536 with at least that many graph slots, the
last partial epoch can use a full frame starting at min(epoch,m−65,536).
`frame` proves that rebasing a legal rank fits and recovers the same
address. The short case is scalar. The complete implementation counts
the successful comparisons in lanes, charges all tail cases and regroups
the equal-letter ranges by original byte order.

## Optimistic construction screen

[fit.rs](fit.rs) used the first 117 admitted blocks, integer scores and a
fixed seed. The two controls maximise D. C maximises 8D−Q with layer sizes
8,8,10,12 and 218 inactive letters. C was selected at `7310cf9e5` before
looking at the other 116 admitted blocks. No claim of a global optimum.
The compact table has 11,739 slots including holes and 11,582 productive
entries. See [tables](tables.txt), [oracle](oracle.txt) and [prices](prices.txt).

| Table | Held D/m | Held Q/m | Maximum extra ns/m for 3% |
|---|---:|---:|---:|
| Two layers | 19.743% | 41.128% | 0.242 |
| Three layers | 25.764% | 51.913% | 0.461 |
| Four layers C | 26.841% | 53.122% | 0.500 |

[cost.py](cost.py) checks the production band counts block by block and
replays the 0.5.35 direct planner. It keeps the same prices for every
corpus. All 198 remaining Wikidata blocks and all 21 other blocks in the
planner's 10T panel bypass this transformation. The full experiment
includes a sixth guard family. Absolute wall and loading slopes below
belong to the Wikidata ×4 placement. There is no distinct-data refit.

Let f = D/m and c be the core-ns per removed visit. With w the stock
m-dependent wire price, b the paired constructor ratio and z every other
new charge per physical row, [ledger.py](ledger.py) inverts the positive
overlap rule once. M is the physical count in millions on ×4.

```text
s = fc − w(b−1) − z
wall = W − κ M (s − α max(s,0))
for target T < W,   z ≤ fc − w(b−1) − (W−T)/(κ M (1−α)).
```

Here W = 146.807 ms, M = 106.270324, w = 0.383914,
c ≤ 1.605104 + 2.032810 under the optimistic visit model. The measured
fresh reference was 137.843 ms. The 3% model gate needs 0.476422 ns/m.
10 GB/s needs 6.807078 ns/m. Even deleting every visit at these prices
alone would miss the latter. The result is useful only in a larger
composition that also removes other work. We give no credit for a
reduction in LONG work, the separate band price, fresh output page
cost, dispatch, CRC or upstream construction. The fixed-117 sensitivity
holds 117 core-ms of the row-spelling term fixed. The pair sensitivity
uses the previous conditional spell credit. Neither is a fitted price.

[Raw paired constructors](measured.txt) used one pinned cloud core,
one warm-up and twelve balanced pairs per block and build, with matched
stock AA wiring and output checks. The stable source loop also compiled
to AVX2 gathers and unsigned minima on Skylake. The pinned nightly is a
constructor diagnostic only. See [disassembly](whole/kernel-assembly.txt).

| Held C | Wire ratio | Extra ns/m | Optimistic ×4 wall | Gain with old w=0.294 / 0.453 |
|---|---:|---:|---:|---:|
| Stable default | 1.8272 | 0.3176 | 140.716 ms | 4.62% / 3.79% |
| Stable JCC32 | 1.8740 | 0.3355 | 140.882 ms | 4.53% / 3.66% |
| Nightly default | 1.7639 | 0.2933 | 140.492 ms | 4.73% / 3.97% |
| Nightly JCC32 | 1.7188 | 0.2760 | 140.331 ms | 4.82% / 4.10% |

This justified a paid implementation on stable. In that row of the
inequality just 19.39 / 17.48 core-ms remained for *all* further costs.
Before spending any of it the eliminated visit must already save at
least 2.958 / 3.025 ns, about 81–83% of the optimistic price. Both
sensitivities fail at z=0. This distinction changes whether it is worth
building the rest. The constructor test by itself cannot settle it.

## Charge the entire mechanism

[export.py](whole/export.py) changes only scratch copies of the pinned
source tree. The ordinary route tests still run first. Only narrow
forward Program construction with valid metadata, at least 96 rows,
16–18 address bits, a fitting dictionary and successful scratch
reservation can use these links. A different width, a capacity miss or
a refusal pays its stock path. No unsafe function was changed.

1. Read original queues, regenerate the ordered AA-band list and count
   successful comparisons. The uncontracted m gives the address space
   and pins. V gives the required number of page-tape entries.
2. Only the *original* successor order is monotone in a band. A skipped
   literal a whose first successor had a different letter b cannot land
   in an a-subinterval in that original order. Use 0 or `u32::MAX`
   according as b<a or b>a **for the range test only**. The
   `exterior` lemma proves equivalence for both bounds. The stored first
   and last AA ranks are the originals. A true positive retains the old
   y. Its predecessor either ends a thick command or is a literal with
   the same letter, so that y cannot have been absorbed across this edge.
   `locate_at` may then walk the new words. This edits the live copy of
   the count byte even when it is inside a merged word. The same rule
   applies to longer equal-letter prefixes. Interior and suffix
   descriptors of pre-existing thick words keep their original ranges.
3. Install the frozen prefix on first use per Program, append the block's
   existing nonliterals, apply the production edit checks with actual
   lengths and restore the original dictionary owner. Reuse of an
   allocated prefix within a call is charged. No input or result survives
   a fresh call. The [safe chase](whole/consume.rs) keeps the 12 lanes,
   32-command quanta, page format and original 96 anchors including the
   mark. It bounds the total by V, requires exactly V and checks the
   single follower cycle. The unchanged final emitter checks the
   expanded byte count and computes the CRC. The normal block/stream
   validation and refusal path still own error reporting.

[The first layout](whole/first/) duplicated 256 identity codes. Three
distinct blocks overran the edit suffix and fell back. The repair at
`699abda26` installs layer zero after the last gather, reuses codes
0..255 and moves the nonliterals up by 11,739. It preserves the old
stop field. Those three examples informed the repair. Distinct is a
transfer check, no longer blind validation. No whole-call timings were
taken before the change.

### Exactness and admission

| Corpus | Program calls | New path | Physical m including bypass | Visits saved | Logical V |
|---|---:|---:|---:|---:|---:|
| Wikidata | 233 | 233 | 26,567,581 | 7,190,470 | 19,377,111 |
| Wikidata ×4 | 932 | 932 | 106,270,324 | 28,761,880 | 77,508,444 |
| Distinct | 2,936 | 2,935 | 594,318,616 | 141,625,043 | 452,693,573 |
| Six guards | 0 | 0 | 0 | 0 | 0 |

[census](whole/results/census) sums only the compressed programs in
`m` and `heads`. [One stock Program](whole/results/bypass) contributes
another 208,973 to both totals in the distinct row above. All 2,936
Program calls there succeeded. The other blocks of the 3,532-block
file are still decoded in the whole call. No cost has been attributed to
them from these counts. Wikidata ×4 has 48,104 hits and 45,860 edited
commands on the new path. Logical V excludes padded and idle lanes.

[tiny.py](tiny.py) exhausts every permutation and pin mask through size
four with four active layers and through size five with two. The
1,211,808 cases include overlaps between these two sweeps. [Witnesses](tiny.txt)
include a wrong payload at an occupied threshold, a disappearing anchor,
double counting, a short cycle, loss of sorted destinations and a count
edit in the wrong copy of a word.

Both final binaries independently matched the stock public result on
the [full panel](whole/results/panel) and [additional adversaries](whole/results/adversaries)
on both public and forced-direct calls. The 1,952 mutation-panel
comparisons include controls. Of these 1,915 returned matching error
debug representations and 37 returned identical bytes. Real Wikidata
and distinct exercised **zero** internal count edits in merged words.
[probe.py](whole/probe.py) makes a real Open block contain 36 isolated
quartets with descending suffixes. The [separate trace](whole/results/edits)
found nine pairs, nine triples and eighteen four-letter words with
internal edits. Many identical insertions instead gave zero such edits.
A count equal to the preceding byte refused and fell back as required.

The exported trial passed [329 release library tests](whole/results/unit)
with 7 ignored under `taskset -c 0-3`. On the initial layout and the
unmodified control the unpinned `the_policy_here` test saw five visible
cores and a four-CPU quota and failed. The stock failure was reproduced
in isolation. All paired calls here use four-core affinity.

### Storage

A 4m graph can occupy 4·2^bits allocated bytes in the safe consumer,
at most 1,048,576 for an eligible block. Padding demand on ×4 sums to
158,975,536 bytes across the 932 constructions. This is neither peak
live memory nor a count of physical zero fills. The extra AA list
reserves at most one 16-byte descriptor per original band. Its observed
capacity peaked at 108,608 bytes on ×4, 133,520 on distinct. The
immutable book uses 11,995·17 = 203,915 bytes plus the small source
tables. On eligible programs the requested slot capacity including all
possible edits is

```text
min(stop, old_dictionary_count + 11739 + 4095)
stop = min(65535, (2^32 − 1) >> bits).
```

The 17 bytes per slot include length. `Vec` capacity may retain a prior
larger allocation. Maximum observed slot and width allocation combined
was 311,355 bytes on ×4, 338,232 on distinct. There is one work graph
per active decoder and the production queue window is four jobs per
worker, up to ten workers. The prefix is per Program in that window.
No new data structure grows with total decoded size. Input, caller
result, original worker buffers, CRC, timing and throughput still count.
[Three separate fresh Linux processes per arm per input](whole/results/memory.txt)
showed median peak RSS changes of +0.33 MiB at ×1, +2.36 MiB at ×4 and
+4.92 MiB on distinct at the tested concurrencies. These are observations,
not bounds on physical i9 usage.

## Whole fresh calls

**STOP pursuing this packed closure at the registered gate.** The
required ×4 point ratio was at most 0.97 with upper 95% endpoint below
1 in **both** builds. Neither meets either condition. Both intervals
include material gains and material losses. This rejects advancement
to physical review under the precommitted rule. It does not establish
a physical slowdown or identify the cause of any residual.

| Route | Workers | Pairs | Default trial / stock [95%] | JCC32 trial / stock [95%] |
|---|---:|---:|---|---|
| ×4 direct | 4 | 12 | **1.074 [0.947, 1.223]** | **1.063 [0.915, 1.223]** |
| ×4 public | 4 | 12 | 1.009 [0.889, 1.146] | 1.024 [0.866, 1.198] |
| Distinct direct | 4 | 6 | 0.952 [0.872, 1.025] | 0.969 [0.834, 1.087] |
| Distinct public | 4 | 6 | 1.008 [0.924, 1.096] | 1.009 [0.870, 1.186] |
| ×1 direct | 1 | 6 | 1.102 [0.823, 1.434] | 0.952 [0.729, 1.282] |
| ×1 public | 1 | 6 | 1.199 [1.019, 1.404] | 1.019 [0.846, 1.247] |

[All 36 cells](whole/results/score), [default observations](whole/results/default.calls),
[JCC32 observations](whole/results/jcc32.calls), [exact gate](whole/results/ledger).
One warm pair per cell then balanced order, geometric ratio of paired
call times and deterministic 20,000-resample paired bootstrap. No
discarded timed pairs. ×4 direct ratios range from 0.782 to 1.573 in
default and 0.698 to 1.529 in JCC32. The bypassed default public control
also showed interval losses for text (1.142) and random (1.470).
Those bounds include the cost of variation between calls and builds.
The failures cannot be cleared by pointing out that those corpora
never run the new code. No guard acceptance is claimed.

The server was a Xeon Platinum 8573C with a four-CPU quota. The real
public API requires eight physical cores for the direct route. The
public measurements are therefore negative controls. The explicit
direct comparison calls the same `attempt_budget` function with the
requested workers, retains all input gates and limit checks, and
re-enters public dispatch on refusal. Stock and trial used the same
compiler and Skylake feature set. See the paired disassembly
[default](whole/results/default.asm.txt) and [aligned](whole/results/jcc32.asm.txt).
Each call timed allocation, all workers, all blocks, placement,
fallback, output and integrity checks. The result was dropped outside
the timer. There is no decoded block cache. The diagnostic export,
untimed parity and memory processes are separate.

This is the implementation frozen at `699abda26`, with comparison and
machine-code checks at `9a8a44f47`. The full-call prediction was
registered at `613b397b6` and hardware-dispatch condition at `66d32d56b`.
No physical validation, production patch or recommendation to weaken
an admission or acceptance gate follows. Saving 27% of logical visits
still left all m constructions, a scan of half the targets, larger
dictionaries and extra visit validation. Neither a cheaper count alone
nor a rearrangement of the prefix has a demonstrated way to cross the
joint bound. A different first-return construction can reuse the
matrix and inequality without inheriting the packed implementation.

## Replay

Run from this directory. `bash replay.sh` checks archived hashes, the
finite oracle, cost-map inversion, raw paired scores and whole-call
decision. `bash replay.sh --live` also rebuilds the training matrix
and frozen reference in fresh exports, reruns the fitting and checks
the Lean file. It needs the pinned crate commit, canonical
`corpora/wikidata.bz2`, Rust 1.99.1 and the Lean project dependencies.
The smoke checks take no new timings.

For independent experiments the commands below use temporary exports
under the repository's `target`. They do not update the frozen results.
The complete suite needs the canonical ×4 and distinct inputs plus the
[census corpora](../../cost-map/census_corpora.py). See the repository's
[distinct builder](../../../bench/wikidata_distinct.py). The pinned
nightly is required only for the optional vector kernel comparison.

```sh
bash time.sh scalar
bash time.sh vector
work=$(mktemp -d)
audit=$(bash whole/build.sh audit)
python3 -B whole/cases.py audit "$audit" > "$work/panel" 2> "$work/counters"
python3 -B whole/cases.py visits "$work/counters"
trace=$(bash whole/build.sh trace)
python3 -B whole/probe.py trace "$trace" > "$work/adversaries" 2> "$work/steps"
python3 -B whole/probe.py summary "$work/steps"
(cd "$(cat "$audit/trial-dir")" && CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 taskset -c 0-3 cargo +1.99.1 test --locked --release --lib)
for mode in default jcc32; do
    stage=$(bash whole/build.sh "$mode")
    python3 -B whole/asm.py "$mode=$stage/calls.s"
    python3 -B whole/cases.py audit "$stage" | cmp - "$work/panel"
    python3 -B whole/probe.py trace "$stage" | cmp - "$work/adversaries"
    if [ "$mode" = default ]; then python3 -B whole/memory.py "$stage" > "$work/memory.txt"; fi
    python3 -B whole/cases.py time "$stage" > "$work/$mode.calls"
done
python3 -B whole/score.py "$work"/{default.calls,jcc32.calls,memory.txt}
```
