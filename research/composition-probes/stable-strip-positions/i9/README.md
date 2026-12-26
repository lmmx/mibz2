# Does ordering transfer to a fresh ten-thread API call?

[Cooperative registration](../../../../bench/cooperative/bench-ordered-rank-j3-i9.json)
for **one reviewed attempt**, comparative development. No production
merge or qualification. The [candidate](../W1.md) met the predeclared
training and held-worker screen in D and J. Its held count saving is
1.50–1.63%, with *more* simulated last-level misses. There is no
justification for treating that range as a physical prediction.

## Prediction and decision frozen before hardware

Keep the [price](../results/prices/prices.md) of 0.564 ms (sensitivity
0.388–0.740) against a 125.757 ms API reference. The prediction is
125.193 ms, 6.700 GB/s, or a **.995515** ratio in each layout.
Report the ratio miss and the conditional prediction based on the
actual control. Locally better than that forecast on simulated counts
does not change this bet.

The 12 Wikidata ×4 pairs at 10 threads in the #3940 [bundle](../../../../frontier/deltas/2026-12-25-front-ranks-adopt-readback.md)
had sample standard deviations of 1.73 and 3.17 percentage points
in log API ratio (default and aligned). With 192 pairs per build an
independent-round, independent-build planning calculation gives 0.13
points of pooled standard error. Treat that as sizing only. Retain
order effects and short-term correlation in the decision. Use three
batches of 64 rotate-and-reverse rounds each, one discarded warmup
round per batch. Total budget 1,500 s, one batch up to 1,100 s
allowing for the first external arm builds. No stopping on an early
signal or redoing a failed attempt. No selective exclusion.

Require final evidence at the reviewed pin. Check registration,
identity, host regime, complete order, hashes, successful exits,
read/API/verification spans, CPU time, budgets and RSS. Within each
layout score log(candidate `api_s` / control `api_s`) paired by
round, then exponentiate the mean. Pool by averaging the two logs
in each round. Bootstrap within batch 20,000 times, seed 3940232.
Sample entire eight-round cycles with replacement, retaining both
builds together. The equal-tail 95% interval uses sorted samples
500 and 19,500 (one-based). Report medians, CPU, RSS peak, enclosing
wall, build, order and batch results too.

**KEEP for integration study only** if each geometric mean is below
one, the pooled upper endpoint is below one and both median RSS
ratios are at most 1.01. Otherwise STOP. A broken grid or identity
prevents a verdict. Do not spend another attempt.

## Controls

All four independent builds use Rust 1.99.1, release, locked, default
features. D has empty RUSTFLAGS. J uses the same fused+jcc+jmp
32-byte branch alignment as the [screen](../screen.md). Source pins
are 935239c7f and 914aa637f. [Inputs](inputs.py) checks the whole
source set before and after the isolated [transformation](../w1.py).
Compute a SHA-256 over sorted relative paths, each followed by NUL
and the 32 raw bytes of its file's SHA-256. The source files are
enumerated in `INPUTS`. A checkout that no longer has the exact
base needs that base commit locally. No network in the child.
The per-arm build cache is keyed by scripts, pinned inputs, compiler
and flags, with executable SHA-256 rechecked at validation.

The parent verifies the pinned compressed single stream per batch.
The [wrapper](child.sh) materialises only four concatenated compressed
streams, checking the resulting SHA-256 before first use and again
on later validations. It execs the unchanged `ab child mibz2-whole`
at ten threads. That child times the fresh public call separately
from input read and output verification. Whole output is
838,800,784 B, the same in all four bypass checks. The cooperative
samples preserve the output hash (`0bb184f44d120804`), not the
separate `out` field. No index, traces, probes, special machine
override, warm decoder or timed wrapper.

Run `just validate-bench-ordered-rank-j3-i9` for a dry check, including
synthetic acceptance, RSS, uncertainty, corrupt span, order, digest
and failure cases. For final evidence use

```sh
python3 -B research/composition-probes/stable-strip-positions/i9/readback.py \
  "$complete_directory" "$reviewed_pin"
```

The validation script originally imported the parent count scorer
instead of this grid scorer. The smoke test caught it before any
physical invocation. The latter is named `readback.py` to remove
the ambiguity.
