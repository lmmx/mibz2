# Fixed-quantum ordering in a fully paid reader

Investigation `decoder-composition--sentinel-tour-paid`. Isolate a
self-stopping interleaved walk of Open's actual retained graph. No
decoder source, public API or default changes. No supplied stages.
This is a research diagnostic, outside production qualification.

## Mechanism

Place 96 anchors at offsets floor(i m/96) from the mark modulo m.
They are distinct for m ≥ 96. Save their outgoing packed edges. Each
anchor now self-loops at a reserved code. Each of eight lanes begins
with its anchor's saved edge and emits 32 codes before testing for a
sentinel. It can never cross the absorbing endpoint. On a hit take
the portion before the first sentinel (possibly the whole quantum),
find the follower by ceil(offset × 96 / m) with equality check and
launch a new fragment in that lane. Otherwise continue. No test for
**termination** between ticks. Rust bounds checks remain. The amount
of unproductive work includes ticks of lanes without pending work.

The marked path can be used only when following the recorded endpoints
from anchor 0 visits all 96 exactly once and returns to anchor 0, with
m emitted real codes. On a permutation this is sufficient. Distinct
anchor segments cannot merge in the interior. All their sites therefore
belong to the marked cycle and their total length excludes any unmarked
cycle. Both edges and original mark survive. Spell to the existing
buffer using the existing 16-byte slots or long spells, and check the
exact pre-RLE1 length. Every refusal restores edges and re-enters
the original walk. Unsupported shapes, including overflow and XOR
links, keep the incumbent. The test builds instrument attempts, actual
successes, visits and peak reserved tape heap. T stores separate code
vectors. L uses a bounded interleaved arena.

## Virtual machine experiments

[First protocol](PROTOCOL.md), [original result](ONE.md), [bounded
form and result](TWO.md). The first serial signal merits one physical
scaling check. Parallel transfer is unresolved on the VM. L missed
its timing gate. No comparison of T and L from different grids.

For exact versions see the first lines of the two host records. To
repeat from a worktree with the pinned corpus and its Python bz2
expansion as RAW, run the following at the root, using fresh directories
for observations. On the current branch use a build with Lean only for
the second invocation. The physical test uses T only.

```sh
P=research/composition-probes/sentinel-tour-paid
mkdir -p target/sentinel-tour
for v in standard lean
do
  rustc --edition 2021 -O --cfg "$v" --test "$P/check.rs" -o target/sentinel-tour/test-"$v"
  target/sentinel-tour/test-"$v" --test-threads=1 --nocapture
done
python3 "$P/build.py"
python3 "$P/guards.py" corpora/wikidata.bz2 T
python3 "$P/grid.py" corpora/wikidata.bz2 "$RAW" target/vm-one SCT
python3 "$P/score.py" target/vm-one SCT
python3 "$P/build.py" --lean
python3 "$P/guards.py" corpora/wikidata.bz2 L
python3 "$P/grid.py" corpora/wikidata.bz2 "$RAW" target/vm-two SCL
python3 "$P/score.py" target/vm-two SCL
```

## Frozen physical question

Does T reduce **whole wall** by at least 3% against both the same-binary
incumbent C and independent stock S on the ten-request default route
without more than 8% growth in peak resident memory? A positive result
warrants further study of the reader route and memory, with all later
qualification separate. Otherwise retain the mathematical observation
and record the failure or uncertainty for this configuration. No
post hoc selection by concurrency. No addition to earlier oracle savings.
The calling-thread consumer, dispatcher, clock and versions preclude a
direct comparison to a historical scalar or pool baseline.

One atomic mechanism trial `bench-sentinel-tour-paid`, expected within
15 min, hard execution cap 20 min including build. This custom
three-arm binary overlay, route and engagement assertion protocol
does not use the cooperative A/B interface. One attempt, no retry
on incomplete data. Independent review and exact-head green checks
before the normal workstation queue. No signal here.

* Unpinned, whole 20 logical CPUs on the i9-10900K. Rust 1.99.1,
  release-like flags, generic x86-64 target with runtime feature
  detection, one codegen unit and fat LTO. Same source tree for both
  builds in a scratch directory. Verify the script matches the
  intended Open insertion site uniquely. Files in src are never edited.
* Pinned Wikidata SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915.
  Four concatenated streams already resident per process. A full
  untimed byte check against Python bz2 for each route and arm precedes
  timing. In a fresh process warm once, then time a new reader from
  compressed input through all 838,800,784 bytes, 1,724 blocks, real
  checks and ordered little-endian u64 fold 2207528678264994632.
  Compare the timed result with the warm pass. No shared decoder,
  cross-copy dictionary, stage clocks or output oracle in timed children.
* Same Seq and W3 contracts as the VM. D10 is BzReader::parallel
  requesting ten, required to choose eight lazy workers and window 32.
  All three must engage the expected 932 eligible walks per pass and T
  must cover 106,270,324 visits. Stock excludes instrumentation.
* Twelve rounds. Random(2026121211) shuffles each route's three arms
  once per triplet, rotating them once per round in that triplet. Shuffle
  route order each round. Record pre-child package temperature, CLOCK
  ticks for process CPU during the timed decode and process VmHWM
  including warmup and resident input. The reference is held only by
  separate validation children. Peak RSS includes allocator effects.
* Void on incomplete, duplicated, incorrect or misordered observations,
  missing required host or validation information, incorrect route,
  failed runner, or a route's median package temperature differing by
  more than 5 °C between T or S and C. Preserve raw data and diagnostics.
* Report all paired ratios by round and route, medians and order
  statistics 3 to 10 (96.14% sign coverage for a continuous median
  under independent pairs, descriptive here given blocking). Continue
  only if both T/C and T/S on D10 have median wall ≤0.97, upper endpoint
  <1 and median paired peak RSS ≤1.08. Serial, W3, CPU and instrumentation
  differences are secondary. They cannot rescue a miss.

Local rehearsal may run anywhere with the corpus. It yields no verdict.

```sh
python3 -B "$P/test_recipe.py"
python3 -B "$P/physical.py" smoke target/sentinel-smoke
```

The queued command is `just submit bench-sentinel-tour-paid` via the
ordinary reviewed path only. Read back the exact receipt and bundle,
verify its SHA-256, then run `python3 -B "$P/physical.py" score EXTRACTED`
on the extracted run directory. Preserve any discrepancy.
