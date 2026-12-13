# Is there room for the fixed-window scanner in the release pool? · frozen plan

Investigation `decoder-composition--tile-mask-pool-arm`. Frozen before any local timing below is taken. It decides one thing: whether the paid i9 pool comparison handed off by [tile-mask-through-worker](../tile-mask-through-worker/README.md#handoff--the-next-experiment) should be built and paid for in the shipped stream topology (one serial scanner, eight workers, a reader), or closed before a Rust receiver is written.

## Why it can be decided before building anything

That handoff's arm keeps a serial scanner, now running Persistent II's fixed-window boundary scanner M at about half the stock scanner's cost, and moves symbol recovery onto the workers. On every thread it therefore does **at least as much work** as the paid oracle arm `S` of the validated ideal-parts model ([receipt](../../../frontier/model/receipt.json), i9-10900K, Wikidata ×4, 10 threads requested, 8 lazy workers, 12 paired rounds), in which the scanner's symbols are supplied and the workers receive them free. So `S` bounds every M arm's possible gain from above, and the same model prices worker-side per-symbol work: the `M` factor (MTF/RLE2 supplied).

[model_room.py](model_room.py) reads the receipt's rows (one output hash, 838,800,784 bytes, 12 rounds) and gives, as median paired differences with the 3rd and 10th of 12 ordered differences:

| Contrast | Ratio | Difference |
|---|---:|---:|
| `S/none`: free scanner, all else real | 0.9236 | −12.26 ms [−13.32, −11.19] |
| `M/none`: free MTF/RLE2, scanner real | 0.9620 | −6.10 ms [−6.71, −4.98] |
| `MS/S`: free MTF/RLE2, scanner already free | 0.8872 | −16.71 ms [−18.22, −12.39] |
| `CS/C`: free scanner, construction already free | 0.7098 | −44.37 ms [−46.90, −40.45] |

The all-real median is 160.61 ms.

## The one local quantity

The M arm adds to each block's worker either symbol recovery (the receivers of #3167) or a restart of the stock table decoder at the block's start (the handoff's alternative). The receivers were timed per ×4 on a 4-CPU Xeon VM at 2.10 GHz: **r = 237.7 ms** (gathered, the smaller of the two frozen medians). What is not yet known on the same host class is the production MTF/RLE2 stage, **m**, which sets how large r is in units the paid model prices.

Measure, on this session's VM (same model string, 4 CPUs at 2.10 GHz), with `examples/phases.rs` at this branch's base, release profile, one pinned CPU, Wikidata ×4 (four copies of the ×1 stream with SHA-256 `82f65ace…9915`), 5 passes, each stage's fastest pass:

- `m`: the MTF (with RLE2) stage;
- `n`: the scanner stage (headers and Huffman).

**Validity:** `n` must lie within ±15% of the recorded stock scanner 181.3 ms per ×4, else the host is not comparable and the result is VOID. The decode must pass `phases`' own check against `decode`.

## Decision rule

Credit the M arm with the whole free-scanner gain (it cannot exceed it), and charge its added worker work at the *smaller*, scanner-real price of MTF/RLE2 scaled by its cost relative to MTF/RLE2. Both choices favour the arm. With x the added worker work (r for the gathered receiver, n for a stock restart):

  bound(x) = 12.26 − 6.10 · x / m   ms per ×4

- **ROOM** for a variant if bound(x) ≥ 8.03 ms (5% of 160.61), that is x/m ≤ 0.693. Build the Rust receiver and register the paid arm.
- **NO ROOM** otherwise. Close the stream-topology pool arm as not worth paying for on the current decoder. It is not a measured loss and transfers no claim about M itself.

Both variants are judged. If the scanner-free price (16.71 ms) were used instead, every x ≥ 0.25 m would fail. This plan uses the favourable one.

## Limits stated in advance

- A per-stage ratio measured on a VM is carried to the i9. The paid model prices *removing* work, and this plan uses that price for *adding* it. The receipts' 14.2 MB per copy of extra traffic and the serial M pass are charged at zero. All three favour the arm.
- The bound is specific to today's construction. `CS/C` shows the scanner worth 44 ms once construction is free. A decoder much cheaper in construction reopens this question; this plan does not decide that case.
- Lab and VM evidence only. No queue entry, adoption or production claim.
