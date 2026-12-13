# Room for the fixed-window scanner in the release pool · result

Investigation `decoder-composition--tile-mask-pool-arm`. Rule frozen in [PLAN.md](PLAN.md) at `2fb423db`; first attempt VOID, rescue frozen at `94ee6802` before it ran. Local VM and frozen paid evidence only.

## Question

#3167 carried Persistent II's fixed-window boundary scanner M through a worker and lost on one thread (+7.4% whole decode). Symbol recovery from M's boundaries cost as much as the stock scan it replaced. It handed off a paid i9 comparison in the release pool, where receivers would run on the workers. Building that comparison needs a Rust receiver with per-thread state, a B5 review and a queue slot. Before paying for those, is there room for it to win at all?

## Method

On every thread, the pool arm does at least as much work as the paid ideal-parts oracle `S`, in which the scanner's symbols arrive free. So `S` bounds the arm's possible gain from above, and the same paid model prices worker-side per-symbol work through `M` (MTF/RLE2 supplied). [model_room.py](model_room.py) reads the validated receipt's rows (i9, Wikidata ×4, 10T, 12 paired rounds, one output hash):

| Contrast | Ratio | Median paired difference [3rd, 10th of 12] |
|---|---:|---:|
| `S/none`: free scanner | 0.9236 | −12.26 ms [−13.32, −11.19] |
| `M/none`: free MTF/RLE2, scanner real | 0.9620 | −6.10 ms [−6.71, −4.98] |
| `MS/S`: free MTF/RLE2, scanner already free | 0.8872 | −16.71 ms [−18.22, −12.39] |
| `CS/C`: free scanner, construction already free | 0.7098 | −44.37 ms [−46.90, −40.45] |

The only unknown is the receiver's cost in MTF/RLE2 units. That was measured locally on one host, one pinned CPU, `taskset -c 2`, Intel Xeon @ 2.10 GHz, 4 CPUs:

- **n** and **r** (gathered receiver) come from #3167's own driver, rebuilt from its `build.sh` against `b292a2ad`, 10 alternating rounds each;
- **m** comes from `examples/phases.rs` at base `e6e8552c`, ×4, the fastest of 5 passes.

## Attempts

**Attempt 1: VOID.** [phases-1.txt](phases-1.txt). The validity check compared phases' scanner stage (≈ 212 ms) with the recorded 181.3 ms. It missed the ±15% band by 1.8 points. Phases times each stage interleaved in decode order, not alone. The descriptive values were disclosed in the plan before the rescue ran.

**Attempt 2: valid.** [driver-2.txt](driver-2.txt), [phases-2.txt](phases-2.txt). The host check used the driver's stock scanner alone: **n = 182.3 ms**, against 181.3 recorded, so it passes. The gathered receiver gave **r = 232.0 ms**, against 237.7 recorded; all 99,917,196 words, 7,124,164 receipts and 681,324 long codes checked in every round. Phases gave MTF + RLE2 1.11 c/B, so **m ≈ 443 ms** per ×4 (±2 ms from rounding), and the scanner stage 0.52 c/B, about 208 ms.

## Verdict under the frozen rule: ROOM, narrowly

bound(x) = 12.26 − 6.10 · x/m. The threshold is 8.03 ms, 5% of 160.61.

| Worker-side variant | x | x/m | bound | Verdict |
|---|---:|---:|---:|---|
| Gathered receiver (#3167 attempt 2) | 232.0 ms | 0.523 | **9.07 ms** | **ROOM** |
| Restart the stock decoder at each block | 207.7 ms | 0.468 | **9.40 ms** | **ROOM** |

Symbol recovery is expensive against the serial *scanner*. It is about half the cost of the worker's MTF/RLE2 stage, and the paid model prices a whole MTF/RLE2 stage at only 6.1 ms of wall time while the scanner stays real. So the pool arm is not excluded before building. The question #3167 handed off deserves its paid answer.

The margin is narrow, and the rule chose the favourable prices on purpose:

- If added worker work is priced as it is once the scanner is already free (16.71 ms per MTF/RLE2 stage), the bounds become 3.5 and 4.4 ms. Both are below threshold.
- The truth lies between the two prices, because the arm relieves the scanner only partly. The plausible paid gain is therefore **about 3.5 to 9.4 ms per ×4 (2–6%) at 10 threads, and a loss is possible.**
- The receipts' 14.2 MB per copy of traffic and the serial M pass are charged at zero.
- `CS/C` says the scanner is worth 44 ms once construction is cheap. The arm gains value as construction improves; this bound is for today's construction.

## Handoff · the paid arm, as now justified

This investigation stops at the decision. The build is not a cheap step: it needs a lab Rust receiver with per-thread state, a B5 review of any new unsafe code, a cooperative recipe and a queue slot, and the deferred-placement run held the queue at 09:05Z. It does not fit in this session's deadline. The comparison, for whoever takes it:

1. **Arms:** v0.5.24 stream lent (SHL), against a lab stream decoder whose scanner thread runs M and sends receipts, code lengths and the block's compressed bytes. Its workers recover symbols before the unchanged MTF, inverse, RLE1 and CRC stages. Prefer the **restart variant** (workers run the stock table decoder over the block's exact bit range, using M only for the block end). It has the better bound, reuses production kernels, needs no per-word receiver and no receipt store, and so likely needs no new unsafe code beyond M's port.
2. **Primary:** Wikidata ×4, 10 threads requested, paired, byte-identical output and every CRC, i9. A frozen decision band centred on the bounds above. The rule must state in advance that a gain below 3.5 ms is the expected failure mode and that it must be preserved.
3. **Report:** scanner-thread and worker CPU, and receipt bytes and lifetimes, alongside wall time. Read every pool result against `S` (148.13 ms), which the arm cannot beat.

No queue entry, adoption or production claim.
