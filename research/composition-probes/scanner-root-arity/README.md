# How much of an extra Huffman lookup reaches the reader?

The [frozen rule](../../../frontier/claims/scanner-root-arity.toml) on master predates the lab change. One standing C5 A/B on Wikidata ×1. Only its two commit slots change. Grouped is the reference at `6b31a07f0af87cdd2af86a308d07a8a891824e70`. The single-symbol arm at [#3116](https://github.com/lmmx/mibz2/pull/3116) is `1f5dd5236f10df18effff74220bad26d4a45be6b`. Its sole source difference is the pair-building threshold of 8,192 instead of 64. A guard in [Huff::build_into](../../../src/huff.rs) also withholds triples in the absence of pairs. No adoption is proposed.

## Verify what changed

From the repository root with both commits available and the pinned input in corpora, run

```sh
p=research/composition-probes/scanner-root-arity
python3 -B "$p/observe.py" > target/root-check
cmp "$p/lookups.txt" target/root-check
```

This requires a checkout matching the reference under src. [observe.py](observe.py) inserts the [existing counter](../prefix-cursor-debt/instrument.py) in private source copies. Check output byte for byte against Python bz2 and compare block boundaries, tables, coalesced selector runs and all decoded symbols. Both scanners consumed 24,979,299 symbols including ends, delivered 209,700,196 bytes and used no retried lookups. All 198 small blocks stayed unchanged. The other 233 changed. The count rises from 12,013,766 to 24,979,299. A special root counts as one even when it needs extra work. A tail lookup that consumes only one symbol counts once.

These are [local counts](lookups.txt). The observer is absent from the timed binaries. The treatment includes the table pass, the different batch and refill loops, instruction layout and downstream consequences. The decoder change is deliberately confined to a test branch.

## Paid readback · 12 December

The [receipt and delta](../../../frontier/deltas/2026-12-12-scanner-root-arity-readback.md) identify the only attempt. Retrieve the archive by commit. Check the hash against the receipt before unpacking. From a clean tree matching the reference for the scorer, with the data at the extracted directory, replay offline.

```sh
p=research/composition-probes/scanner-root-arity
a=release-scaling/run-20261212T194044Z.tar.gz
git show d473d300ece6cb86126e79b0478faf57ffde7f1a:"$a" > target/roots.tar.gz
echo '80f64d8351dd896103c2aa5cd832d5a19ddbff954ebe8f409c52c705dd46c04e  target/roots.tar.gz' | sha256sum -c -
mkdir -p target/roots
tar -xf target/roots.tar.gz -C target/roots
cargo build --release --example ab
python3 -B "$p/readback.py" "$(dirname "$(find target/roots -name commit.txt -print -quit)")" > target/roots.txt
cmp "$p/grid.txt" target/roots.txt
```

All 240 rows passed including lbzip2. [Readback](readback.py) checks the build pins, input, exact grid, bytes, hash, host, copies and byte equality of the regenerated summary. [Full grid](grid.txt) reports the standing paired log-ratio estimates with 95% intervals. First ratio is elapsed, second CPU. Sole primary at 10 requested threads **1.342 [1.331, 1.352]** for single / packed clears the lower-bound test of 1.150. Prioritise grouped scanner progress. Packed at the median takes 48.25 ms (4.35 GB/s), still 27.28 ms over the 20.970 ms target for one copy.

An accounting check using arithmetic means of the same ten rounds explains why a count of lookup work cannot price delivery. CPU includes the process. Wall ends at the last byte read. The nominal capacity left over is T × wall − CPU on the T allowed CPUs. The change single minus packed is exact to rounding.

| Allowed CPUs | Workers observed | ΔCPU (core-ms) | Δwall (ms) | Δleft over (core-ms) | Average cores used, packed → single |
|---:|---:|---:|---:|---:|---:|
| 4 | 3 | +22.41 | +1.37 | −16.93 | 3.35 → 3.49 |
| 8 | 6 | +20.37 | +10.68 | +65.07 | 6.42 → 5.67 |
| 10 | 7 | +21.48 | +16.47 | +143.22 | 7.41 → 5.85 |

At four the extra work fills some available capacity. At ten it expands the time over which there is unused capacity. Summed sampled run-queue wait averages 0.05 ms in both ten-thread cells. Scanner samples move from 20–30 ms to 50 ms there. They also move from 30 to 50 ms at four. The per-thread split has 10 ms ticks and may miss final service. Use getrusage for total CPU. The standing spinner occupies CPU 19 through ten threads and shares a core with the decoder at ten. The larger requests are unpinned with eight workers and no spinner. Large elapsed ratios persist there.

The residual includes deliberately unoccupied slots. It cannot locate stalls. A change of thread setting also changes the worker policy and affinity. Run-queue delay is distinct from waiting on a dependency. No counters attribute traffic here. The paired effect concerns the complete scanner treatment, including smaller tables in the single arm. A new grouping must make the next lookup available economically on its own path. Its lookups per symbol alone cannot price it.
