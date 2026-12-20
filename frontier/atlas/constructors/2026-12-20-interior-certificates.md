# R1 · Carry word-interior certificates into settlement

20 December 2026 · `decoder-composition--carried-facts` ·
[object and proof](../products/2026-12-20-interior-certificates.md) ·
[protocol](../../../research/composition-probes/carried-facts/README.md)

**Cell.** Control `6efb039ecb2ed8d5ecc57b51a078aac3f16a36de` with
`par-fused,worker-kernel-stack,split-flatq`. Local overlay
[2b8ded33d](https://github.com/lmmx/mibz2/blob/2b8ded33de27bda6c1ce9976bf482b172e8a9d6a/research/composition-probes/carried-facts/trials/interior.rs).
[Price and diagnostic freeze](https://github.com/lmmx/mibz2/commit/4e26cfdd05689be9906d0f6d294d4fdda47e9702).
The 1% paid screen stopped every proposal. The top two were then
fixed as diagnostics with no retrospective change to the screen.
Wikidata ×1, bench-data `a0692452`, compressed SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
First 117 Open blocks for calibration, final 116 held out. Rust
1.99.1 release on Xeon Platinum 8573C, CPU 2. JCC32 adds
`-C llvm-args=-x86-branches-within-32B-boundaries`.

**Online.** The producer clock covers assignment and sealing, including the LONG scan.
The consumer clock covers spelling through fused settlement, including all visit markers.
No offline discovery, selection or materialisation. Zero stored bytes
outside the decoder. Selection, checks, construction and materialisation
are included in their actual phases. No separately timed prebuilt input.
106,866 LONG bands, 10,244,526 bytes scanned and 1,708,133 LONG visits. Peak capacity of the word and marker vectors together was 4,704 bytes in the diagnostic.
These are incremental capacities, excluding shared storage and test
oracles. No resident-set estimate from the vector capacities.

**Matched clocks.** Each line gives independent medians in ms,
median of paired ratios, ratio of sums and trial wins in 15 alternating
pairs after warm-up. Combine clocks *inside* each observation. A second
binary removes the inner clocks and measures from compact symbols
through block CRC. It excludes scan and parallel scheduling.

| Layout | Scope | Control | Trial | Paired | Sum | Wins |
|---|---|---:|---:|---:|---:|---:|
| default | Producer ×233 | 19.838 | 25.068 | 1.258433 | 1.253674 | 4 |
| default | Consumer ×233 | 93.679 | 115.693 | 1.248434 | 1.241552 | 2 |
| default | Both ×233 | 114.148 | 141.178 | 1.258387 | 1.243643 | 2 |
| default | Held worker ×116 | 189.589 | 199.100 | 1.051263 | 1.082397 | 3 |
| default | Worker ×431 | 379.398 | 397.789 | 1.056544 | 1.047003 | 2 |
| jcc32 | Producer ×233 | 22.144 | 24.185 | 1.158320 | 1.179808 | 2 |
| jcc32 | Consumer ×233 | 92.388 | 116.073 | 1.237276 | 1.256695 | 0 |
| jcc32 | Both ×233 | 113.368 | 139.352 | 1.214708 | 1.242808 | 0 |
| jcc32 | Held worker ×116 | 185.777 | 201.758 | 1.063876 | 1.037377 | 3 |
| jcc32 | Worker ×431 | 370.644 | 401.448 | 1.062939 | 1.053538 | 3 |

[Kernel totals](../../../research/composition-probes/carried-facts/results/R1-kernel.tsv),
[worker totals and order splits](../../../research/composition-probes/carried-facts/results/R1-worker.tsv),
[all pairs and check transcripts](../../../research/composition-probes/carried-facts/results/).
On both builds the [panel](../../../research/composition-probes/carried-facts/trials/panel.rs)
compared the marked row, bit width, all edges, lengths, inline slots
and spelling tape on 233/233 Open blocks. Both arms reproduced
209,700,196 reference bytes and all 431 block CRCs with zero retries.
The measured boundary and input differ from the standalone atlas
operations. No promotion of a catalogue price from this comparison.

**STOP.** The +28.57 and +24.20 point kernel misses far exceed
what lost alignment alone can explain. [Training-only ablation](../../../research/composition-probes/carried-facts/results/R1-ablate.tsv)
at `724592ea3b0d970e4ebe6922ca9eb3ed7e350693` charged 16.44
and 8.43 local ns per visit for sparse marker generation, against
the modeled i9 allowance of 1.36 ns. Both lost 8/8 training pairs
on that step. Even the final filter lost at the median. Both held
worker orders regressed in both layouts. No physical request.

The timed control shares the diagnostic dispatch and LONG lookup.
An independent review found a possible marker lifetime leak on
ordinary fallback outside these zero-retry measurements. The fix
at `ccde956873cd35ac7b220376bbdfebebb3b901b1` confines activation
to the split route. [Untimed recovery](../../../research/composition-probes/carried-facts/trials/retry.py)
forced 233 late refusals and 233 normal reuses per layout, exact on
all 431 outputs and CRCs. No retiming or portability claim.

**Coverage check.** [The scalar replay](../../../research/composition-probes/carried-facts/margins/README.md)
matches every grant and every vector call in both layouts. Only
1,222,365 of the 1,658,882 ideal interiors saved comparisons. CRC
still consumes every byte. At the original byte differential, even
free masks leave a default modeled ratio of 0.99019 after the
dictionary scan. With even the scan free the visit budget for a
1% saving is 0.179 ns.
