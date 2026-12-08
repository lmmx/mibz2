# Synthesis, thirty-eighth pass: the release gate's text cells cannot see a station, and today's binding misses sit inside their own run's null

*29 November 2026. Recurring `synthesise` claim. Read: every delta added since pass 36 (#1587), and pass 37 (#1630, written in parallel with this one), in particular `plan-schedule-i9-stop`, `explore-multistream-head-split`, `explore-rle1-placebo-layout`, `rle1-2load-random-discriminator` (and `-2`), `release-0-5-20-readback` and `preflight-check-only-workflows-review`; DECODER.md; `docs/notebook/2026-11-28-explore-shipped-knee-worker-bound.md`; claims `multistream-head-split`, `rle1-2load-split-arms` and `pinned-trim-cliffs-rescue`. Re-read cold: the v0.5.20 preflight bundle `release-preflight/20261129T134010Z.tar.gz` on `origin/evidence` `5b9acb49` (SHA-256 `cf8c44a3…ecf7`, recomputed and matching its sidecar), from its `runs.jsonl` (744 rows).*

## 1. The preflight's text corpus is lifecycle-bound above 2T

The gate generates its text with `ab gen … 4`. In the bundle that is **15,626,248 bytes out**, about 17 blocks at 900k. Medians over 12 rounds (base arm; the candidate is within a millisecond at every cell):

| threads | 1 | 2 | 4 | 8 | 10 | 12 | 16 | 20 |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| wall, ms | 47.9 | 31.3 | 24.7 | 20.8 | 21.8 | 27.8 | 27.5 | 27.7 |
| process CPU, s (first candidate row) | 0.047 | 0.059 | 0.071 | 0.103 | 0.110 | 0.145 | 0.137 | 0.143 |

The best speedup is 2.3x at 8T. Process CPU triples while the wall stops falling, and above 8T the wall rises. Every `thread_cpu` entry is 0 or 10 ms, so the per-thread field cannot attribute anything at this size. The surface's lifecycle cost alone (`T_fixed` = 16.1 ms at 8W: spawn, first chunk, 4 KiB minor faults, teardown) is three-quarters of the 8T wall. This is the 28 November explore's finding on the 52.8 MB recalibration text ("neither station sets it … the lifecycle term binds text"), here on an input a third that size.

Consequences:

- **What the gate sees on text.** At 1T, #1343's scanner gain shows as expected: text 0.9738 [0.9649, 0.9827], about a 25% scan share times the −10.3% text-guard scan gain. From 4T upwards the text cells guard the lifecycle (spawn, window and teardown regressions would show) but cannot detect a scanner or worker regression of a few percent. The 16T and 20T intervals (1.0305 [0.985, 1.078], 1.0423 [0.962, 1.129]) are the widest in the table for the same reason: a ~28 ms wall made mostly of fixed cost. This is not a defect in the 0.5.20 verdict (PASS stands, and Wikidata carries the stations), but "text neutral at 2–20T" is not evidence about any station.
- **The `multistream-head-split` premise is out of date.** Its i9 prediction (split/shipped 0.49–0.79 at c = 10 on text) rests on "on the i9 text is scanner-bound and flat from k = 5 to 10" (`text-knee-i9`, 27 Nov). The later DECODER.md bullet (28 Nov, shipped default features) says text is set by neither station, and this bundle agrees. The oracle's split arm (`examples/stream_split_oracle.rs`) runs c scoped threads, each decoding whole streams serially with `decode_with::<OpenCells>`: no scanner thread, no window, no reader coupling. On text, a split win on the i9 would therefore come largely from removing the coupling and lifecycle part of the third term, not from removing the scan. That is still a lever, but a different one from the claim's, and the (S + W)/c model ignores it. Before data, the claim's recipe should record `wall − max(S, W/k)` for `decode_parallel(c − 1)` on the same files (the `ab-station-ledger` method), so that a PASS can be split between scan and lifecycle. The text x4 files it names (~60 MB) are in the size class where the lifecycle term binds.

## 2. Three of today's deciding misses are no larger than their own run's null

| verdict | deciding miss | the in-run null on the same machine |
|---|---|---|
| `plan-schedule-and-lazy-threshold` STOP (#1282, i9) | unpinned 8T RSS 1.0213x vs ≤ 1.02x, on a cell dispatched identically at base and head | 19 dispatch-identical cells: RSS 0.986–1.021x; text pinned 4T wall 1.0133 [1.0052, 1.0216]; base RSS at the failing cell spans 60.9–64.9 MB over 12 rounds |
| RLE1 2-load head, `random` 1T (CI) | +2.6% (AMD) | placebo with no dispatched change: `random` +1.9% (+0.2, +3.6) 1T (AMD), +2.8% (+2.0, +3.7) (Intel); `records` +3.2% 4T; byte-identical MTF+RLE2 stage +4.6% (+4.2, +5.0) |
| `forward-emission-promote-decision` (i9, awaiting Louis) | +512 KiB median RSS step on one 1-thread cell | stated in the claim as below one ~900 KiB allocation quantum |

The v0.5.20 preflight adds a fourth case with the opposite sign. Its only beyond-noise Wikidata gain is 2T 0.977 [0.961, 0.993]. At 2T the scanner thread spends ~30 ms against ~160 ms on each worker, so #1343's station does not bind there. Either `src/huff.rs` is a worker lever as well (`classify_paths` already calls it worker-cost-exact), or this is the layout shift pass 36 found: 0/327 functions keep their 64-byte alignment after a 1 KB change.

None of this reopens a verdict (C2 holds; `plan-schedule` and the RLE1 head stay STOPped as registered). It is a design input, and C6 delegates design to whoever freezes the next registration:

- **For code-change arms, the null should share the head's layout.** The placebo-layout explore showed a `black_box` placebo keeps head's alignment on only 159/326 functions, and a `#[used]` static on 89/329. `rle1-2load-split-arms` builds each arm as "that file with one `black_box` dispatch swapped", and its once-only re-check runs against that same placebo. It inherits the flaw. The same-binary run-time switch (`Kernels` field or a once-a-block relaxed atomic, a new `ab` arm) holds layout fixed by construction, and `layout_census.py` checks a candidate in seconds. Freezing that design before data is not a C2 relaxation.
- **RSS gates should be set against the null cells' spread, or in allocation quanta.** `pinned-trim-cliffs-rescue` already allows "dispatch-identical cells reported as a measured null". The table above is the evidence that this choice matters: a ±2% median-RSS bar on an unchanged 8T cell fails about as often as the base arm's own 6.5% spread allows.
- **The input-window trim may narrow the RSS null.** Speculative, not measured: the census puts 24–28 MiB of the 8T footprint in input buffers whose growth (`ChannelSource::buf` doubling once `drop_n < COMPACT` skips a drain) depends on timing. A 4 MB base spread at unpinned 8T is the size of one 4 MiB `CHUNK` being resident or not. If that is the source, `input-window-rss-trim`'s pre-growth drain and 512 KiB chunks would shrink the RSS noise as well as the RSS. Its taker can test this for free in gate 2: report the per-cell RSS spread at base and head, not only the medians.

## 3. Against pass 37

Pass 37 (#1630, same afternoon, the plan-schedule bundle) derives a work bound for pinned Wikidata and reads the 10T 8/32 dead end's text failure as "text (scanner-bound)", then joins it with the multistream split as one plan chosen from k* = W/S. Its Wikidata law is untouched by this note. The text half needs §1's correction: on the shipped build at these corpus sizes text is bound by the lifecycle term, not the scanner, so a k*-conditioned plan has a third regime (wall − max(S, W/k) dominant), where neither more workers nor a scan-free split pays through the stations. That is also where the 28 November explore found more workers making text slower (6/24 ÷ 8/32 = 0.873 unpinned 10T).

## Not opened

No new claims (consolidation pressure is ELEVATED). One flag (on `multistream-head-split`, narrow) and two notes for idea-stage registrations, carried in the delta.
