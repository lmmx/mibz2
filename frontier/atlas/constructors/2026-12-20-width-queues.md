# W1 · Resolve successor epochs and widths at seal

20 December 2026 · `decoder-composition--carried-facts` ·
[object and proof](../products/2026-12-20-width-queues.md) ·
[protocol](../../../research/composition-probes/carried-facts/README.md)

**Cell.** Control `6efb039ecb2ed8d5ecc57b51a078aac3f16a36de` with
`par-fused,worker-kernel-stack,split-flatq`. Local overlay
[7a5a3e8e6](https://github.com/lmmx/mibz2/blob/7a5a3e8e61c335c6d64d3b14e93b33e294c5fa12/research/composition-probes/carried-facts/trials/width.rs).
[Price and diagnostic freeze](https://github.com/lmmx/mibz2/commit/4e26cfdd05689be9906d0f6d294d4fdda47e9702).
The 1% paid screen stopped every proposal. The top two were then
fixed as diagnostics with no retrospective change to the screen.
Wikidata ×1, bench-data `a0692452`, compressed SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
First 117 Open blocks for calibration, final 116 held out. Rust
1.99.1 release on Xeon Platinum 8573C, CPU 2. JCC32 adds
`-C llvm-args=-x86-branches-within-32B-boundaries`.

**Online.** The producer clock covers assignment and sealing, including all ticket issue.
The consumer clock covers wiring from queues and tickets to packed edges.
No offline discovery, selection or materialisation. Zero stored bytes
outside the decoder. Selection, checks, construction and materialisation
are included in their actual phases. No separately timed prebuilt input.
206,749 short, 113,219 medium and 522,401 long tickets. The observed peak across the three recycled vectors was 196,608 bytes per worker, before credit for replacing the band stream.
These are incremental capacities, excluding shared storage and test
oracles. No resident-set estimate from the vector capacities.

**Matched clocks.** Each line gives independent medians in ms,
median of paired ratios, ratio of sums and trial wins in 15 alternating
pairs after warm-up. Combine clocks *inside* each observation. A second
binary removes the inner clocks and measures from compact symbols
through block CRC. It excludes scan and parallel scheduling.

| Layout | Scope | Control | Trial | Paired | Sum | Wins |
|---|---|---:|---:|---:|---:|---:|
| default | Producer ×233 | 29.796 | 34.115 | 1.169604 | 1.179801 | 5 |
| default | Consumer ×233 | 34.357 | 21.491 | 0.630903 | 0.635817 | 15 |
| default | Both ×233 | 64.625 | 58.148 | 0.894068 | 0.883069 | 13 |
| default | Held worker ×116 | 192.704 | 185.509 | 0.967726 | 0.971591 | 11 |
| default | Worker ×431 | 383.048 | 373.563 | 0.954290 | 0.974978 | 11 |
| jcc32 | Producer ×233 | 23.580 | 27.625 | 1.198002 | 1.135210 | 4 |
| jcc32 | Consumer ×233 | 31.187 | 16.416 | 0.509313 | 0.489842 | 15 |
| jcc32 | Both ×233 | 54.061 | 45.834 | 0.819262 | 0.764347 | 15 |
| jcc32 | Held worker ×116 | 199.163 | 193.009 | 0.994439 | 0.984288 | 8 |
| jcc32 | Worker ×431 | 396.924 | 386.100 | 0.981859 | 0.977409 | 10 |

[Kernel totals](../../../research/composition-probes/carried-facts/results/W1-kernel.tsv),
[worker totals and order splits](../../../research/composition-probes/carried-facts/results/W1-worker.tsv),
[all pairs and check transcripts](../../../research/composition-probes/carried-facts/results/).
On both builds the [panel](../../../research/composition-probes/carried-facts/trials/panel.rs)
compared the marked row, bit width, all edges, lengths, inline slots
and spelling tape on 233/233 Open blocks. Both arms reproduced
209,700,196 reference bytes and all 431 block CRCs with zero retries.
The measured boundary and input differ from the standalone atlas
operations. No promotion of a catalogue price from this comparison.

**Transfer.** Actual kernel ratios beat the aligned prediction by
9.58 points. At the median aligned pair the changed share of the seal
clock accounts for 8.37 points. The local default miss was +0.08.
See [C.9](../../../docs/journal/2026-12-20-astra-codesign.md#c9--w1-resolve-width-and-epoch-at-seal).
Only eight aligned held-out pairs won. Both orders and both builds
were positive, qualifying this diagnostic for a bounded port.

[Separate experimental source](https://github.com/lmmx/mibz2/tree/31914c851b187893b5a5c183fd20013fd87c66d1)
limits each queue to 8,192 tickets, at most 393,216 logical bytes
per worker. Refuse before the chase on any overflow or incompatible
layout. The port forbids new unsafe code. Independent
[review](https://github.com/lmmx/mibz2/pull/3791#pullrequestreview-6428034072)
covers label reconstruction, late refusal, reused storage and the
unchanged unchecked consumers. The [registration](https://github.com/lmmx/mibz2/blob/34437afd29b4fe785e1f1d16e3c95a9b0098ddad/research/width-queue-transfer/README.md)
is frozen at `34437afd29b4fe785e1f1d16e3c95a9b0098ddad`,
[queue #3792](https://github.com/lmmx/mibz2/pull/3792). Compare full
decode at ten threads to the same split worker without retained ranks.

**Physical STOP.** [Complete score](../../../research/composition-probes/carried-facts/results/W1-i9.json)
from `a23046813fb8c4c80cf264d724e32cf6c2794c02` on the
i9-10900K with Rust 1.99.1, full Wikidata ×4, 16 pairs per build.
Two verified batches, 285.599 seconds charged. Retain only if
default ≤0.99 and aligned <1. Both missed.

| Layout | Control → trial ms | Paired wall | Wins | Sum | Paired CPU | Peak KiB |
|---|---:|---:|---:|---:|---:|---:|
| Default | 98.310 → 98.539 | 1.002927 | 6/16 | 1.023344 | 1.005208 | 120,560 → 124,096 |
| JCC32 | 98.900 → 98.804 | 1.000015 | 8/16 | 0.999072 | 0.994845 | 120,736 → 121,376 |

[Within-batch and order sensitivity](../../../docs/journal/2026-12-20-astra-codesign.md#c18--width-queues-on-the-i9).
Misses +1.069 and +1.324 points from the frozen transfer estimate.
These clocks cannot establish whether the local consumer saving
survived in isolation. Keep the measured result scoped to the exact
producer and consumer at these pins. No repeated request.

**Sensitivity.** [Replaying the paper terms](../../../research/composition-probes/carried-facts/margins/residuals.json)
from the measured paired result, deleting all production and reloads
gives 0.99723 default. Even if large-loop exits also disappear, the
whole replacement has 0.425 ns per interval to clear 0.99. The measured
sequential issue proxy costs 0.483 ns. This comparison holds the
unexplained transfer loss fixed. A different layout could change it.
