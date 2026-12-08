# Synthesis, pass 48: runt dilution on a cloud VM is below the VM's own noise

Synthesis, 30 November 2026, master `da42397b`, 4-vCPU cloud VM, `examples/bzcat` at t = 4.
Deltas read since pass 47: `bench-text-corpus-fixed`, `explore-7zip-encoder`,
`multistream-head-split-verdict` (pass 47 already covered the stream-split bundle).

## The relation tested

`explore-7zip-encoder` found lbzip2's alternating ~600 B runts cost about +16% at t = 4,
s = 16 on a binary tar, while 7-Zip's grouped ~14 KB pieces cost nothing, and read that as
"runt shape (alternation), not count, sets the dilution". That comparison changes shape and
size together. It was added to `runt-exempt-window-rows` as a sharper corpus for that claim's
VM gate. Two things in the explore's own census also bear on it:

- **Text had no runts.** On text, lbzip2 wrote 56 blocks against bzip2's 54, with no block
  under 20 KB compressed; pbzip2 wrote 11. "Text is null for every encoder" therefore says
  nothing about whether text tolerates dilution; there was nothing to dilute.
- **7-Zip's pieces come in 11 runs of about 24.** A burst longer than the window dilutes it
  only while the scanner crosses the burst, which is short because the pieces are small;
  alternation dilutes it for the whole file.

So I cut one 48 MiB binary tar (`/usr/lib/x86_64-linux-gnu`, `sha256.txt`) into reference
`bzip2 -9` streams, one block each, to separate shape from size at a fixed runt size
(`make.py`, `rule.txt` frozen before data, pushed in `5c2f554a`):
BASE (860,000 B pieces), ALT (859,400 B / 600 B alternating), GRP (20 full, then 20 runts).
Run 2 (addendum frozen after run 1's data, before run 2's) added lbzip2 2.5 `-9 -n4` of the
same bytes (LBZ: 100 blocks, 44 runts of 620-4,161 B, alternating) and LBZCUT, the same
bytes cut at exactly LBZ's block boundaries but encoded by reference bzip2
(`make_lbzcut.py`, `lbz.sizes`). All six files decode byte-exact through mibz2 and `bzip2 -d`.

## Results (paired geometric-mean ratios, 95% bootstrap CI)

Run 1, 10 rounds (`rows.jsonl`, `table.txt`):

| ratio | value |
|---|---|
| ALT16 / BASE16 | 1.008 [0.950, 1.065] |
| GRP16 / BASE16 | 1.086 [0.996, 1.173] |
| ALT16 / BASE8 | 0.978 [0.925, 1.032] |
| ALT32 / BASE32 | 1.112 [1.028, 1.203] |

Frozen verdict: **null**. The rule's precondition, ALT16/BASE16 lower bound > 1.02, fails,
so neither H-place nor H-shape is tested.

Run 2, 12 rounds (`rows2.jsonl`, `table2.txt`):

| ratio | value |
|---|---|
| LBZ16 / BASE16 | 0.996 [0.929, 1.061] |
| LBZ16 / LBZCUT16 | 0.934 [0.879, 0.998] |
| LBZCUT16 / BASE16 | 1.067 [0.995, 1.134] |
| ALT16 / BASE16 | 1.115 [1.047, 1.191] |
| LBZ32 / LBZ16 | 1.006 [0.953, 1.059] |

Frozen verdict: **none of the three branches fires** (encoding, places, neither).

## What it means

- **The identical cell disagrees with itself.** ALT16/BASE16, same files, binary and
  machine, is 1.008 [0.950, 1.065] in run 1 and 1.115 [1.047, 1.191] in run 2. Run 1's other
  cells move in directions no window model predicts: ALT is relatively *worse* at 32 slots
  (1.112) than at 16 (1.008), and BASE32/BASE16 is 0.927 in one run and 0.983 in the other. Per-cell CV is 6-12%
  (`noise.txt`). On this class of VM, a single 10-round cell resolves nothing below about
  ±8%, and a non-replicated "+X%" of that size is weak evidence.
- **lbzip2's own alternating runts cost nothing measurable here**: LBZ16/BASE16 0.996,
  whose CI excludes the explore's 1.144 (its frozen MATERIAL cell) and 1.158 (its
  descriptive slot table). The corpora differ (two containers' `/usr/lib`), so this is a
  failure to reproduce, not a refutation.
- **What still stands about runt dilution:** the mechanism (`Shared::full` counts places,
  so runts take places with no work, `src/parallel.rs`) is real and exact. The one
  physical measurement is small: -0.76% at k = 8 on the i9 (`eight-worker-coupling.md`).
  The VM magnitudes (1.06-1.09 dump/bzip2 on 16 slots, -3..-12% in the claim's 2-vCPU
  preview, +16% in the explore) are each from one run and are of the size this VM swings
  between runs.
- **For `runt-exempt-window-rows`:** its stop test's VM arm (">= 3.0% ... on a quiet
  4-vCPU runner") can be passed or failed by VM noise of this size unless the runner is
  verified quiet. The i9 arm (k = 8, >= 0.5%, CI excluding 1) is the informative one. A
  taker should register replicated VM runs (two runs agreeing) or lean on the i9 leg. A
  dated note says so on the claim; its frozen stop test is not edited (C2).
- **Text corpus (`bench-text-corpus-fixed`).** Pass 47 noted that the text-walk-l3 and
  stream-split bundles read different text. That was the moving corpus (52.79-55.56 MB
  across 29-30 November bundles); from #1740 on it is pinned to v0.5.22's tree. The
  `fallback-walk-footprint` question (3) snoop cell will read the pinned text, so its
  ratios compare within recipe, as pass 47's did, but not byte for byte with 93df8c47.

## Caveats

One VM, two runs, no CPU pinning, no isolation from neighbours: this pass measures that
VM's noise as much as anything. Run 2's lbzip2 and LBZCUT files exist only in run 2. The
runts here are separate streams (stream header and combined CRC per runt), unlike lbzip2's
in-stream runts; LBZ covers the in-stream case.
