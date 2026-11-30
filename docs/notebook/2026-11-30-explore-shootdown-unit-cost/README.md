# On text, neither shootdowns nor sleeps carry wall: an independent check of synthesis pass 42's meter

In one line: I ran an independent calibration of the churn, on master with env-only arms at t = 4, so the VM isn't oversubscribed. It agrees with pass 42 (`docs/notebook/2026-11-29-synthesis-forty-second-pass/`) that the 29 November shootdowns note's assumed 5 µs is wrong, but it measures directly on text what pass 42 had to carry over from pattern. On text, an arena-only allocator doubles the shootdowns and quarters the voluntary switches, and wall does not move. So `fallback-walk-footprint`'s kernel route stays bounded out, more tightly than pass 42's ~5 ms.

**How this came about.** I froze `rule.txt` and ran it before pass 42 merged, with the same question: what does a counted shootdown cost? My headline was "not bounded out", from the CPU-per-shootdown statistic below. Pass 42 merged first and argued that shootdowns are the wrong meter. Re-read against that argument, my own text arms favour pass 42 (§3, `meter.py`, written after both the data and pass 42, so descriptive). The frozen verdict is reported unchanged.

- **Machine:** a 4-vCPU Xeon VM with no PMU, the same class as both earlier notes.
- **Build:** master `35838abd` (`src/` identical to v0.5.21), default features. The probe is the shootdowns note's `probe.rs`, unchanged: one `decode_parallel(data, 4)` a process with a `getrusage` delta. The shootdown count is the delta of the `/proc/interrupts` `TLB` row over all CPUs.
- **Corpora:** `ab gen 4` pattern (1,116 B) and `ab gen 8` text.
- **Arms:** environment only, one binary. `churn` is `MALLOC_MMAP_THRESHOLD_=131072`, the macOS wheels' regime. `big` sets the mmap and trim thresholds to 256 MiB, so nothing is mmapped. `default` sets nothing.
- **Runs:** 30 shuffled rounds (`harness.py`). `rows.jsonl` has 180 rows, SHA-256 `7be2cf4300579b88348be2a3d3bd68e0892ab8bed7bd5d7f39ee6b4a8dc2b996`. Bootstrap 95% intervals on differences of medians.

## 1. Medians

| corpus | env | wall ms | user ms | sys ms | CPU ms | shootdowns | vol. ctxsw | minflt |
|---|---|--:|--:|--:|--:|--:|--:|--:|
| pattern | churn | 25.3 | 39.2 | 31.2 | 71.2 | 126.5 | 88.5 | 14,530 |
| pattern | default | 23.6 | 40.9 | 28.7 | 71.5 | 73 | 75 | 14,329 |
| pattern | big | 21.4 | 39.4 | 24.6 | 64.6 | 6 | 31 | 14,038 |
| text | churn | 58.4 | 145.6 | 37.9 | 186.7 | 333 | 83 | 21,497 |
| text | default | 56.4 | 146.1 | 41.7 | 186.8 | 253 | 125 | 21,783 |
| text | big | 56.7 | 149.3 | 48.3 | 197.6 | 551 | 28.5 | 26,491 |

## 2. The frozen statistic

The frozen statistic was pattern's k = ΔCPU / Δshootdowns, churn against big: **54 µs [14.5, 113]**. The rule's bands were HOLDS at ≤ 20 µs and FAILS at ≥ 60 µs, so the verdict is **UNRESOLVED**. Like pass 42's 358 µs [84, 552] of wall a shootdown, this rejects the 5 µs price. Taken alone, it would say text's ~600 shootdowns cost 9-68 ms. That reading assumes shootdowns carry the cost, and §3 shows they don't.

## 3. Which meter carries the wall (descriptive, after pass 42)

| contrast | Δwall ms | Δshootdowns | Δvol. ctxsw | wall per switch, µs |
|---|--:|--:|--:|--:|
| pattern churn − big | **+3.91 [+2.09, +5.02]** | +120.5 | +57.5 | **65 [37, 101]** |
| pattern default − big | +2.17 [+0.94, +3.88] | +67 | +44 | 51 [21, 94] |
| text churn − big | +1.71 [−1.97, +3.74] | **−218** | +54.5 | 28 [−35, 66] |
| text default − big | **−0.27 [−3.09, +2.69]** | **−298** | **+96.5** | **−2 [−38, 38]** |

- **Pattern without oversubscription:** the churn costs 51-65 µs of wall per extra voluntary switch at t = 4. Pass 42 measured ~100 µs at 8T on 4 vCPUs and warned that oversubscription could inflate it. The non-oversubscribed price is lower, but of the same order.
- **Text separates the two meters:** moving from default glibc to the arena-only allocator *adds* about 300 shootdowns (the arena-side source the shootdowns note found) and *removes* about 97 voluntary switches. Wall is unchanged within ±3 ms. So on text neither 300 shootdowns nor 97 sleeps costs measurable wall. This is pass 42's §1 claim ("shootdowns are not where the time goes") tested on the corpus it was about, rather than carried over from pattern.
- **Text's CPU moves the other way:** big costs CPU (+10.8 ms), all in sys, and comes with about 4,700 extra faults. That is the arena allocator's first touches, not churn.

## What follows

- **For `fallback-walk-footprint` (idea), question (1):** the kernel alternative stays bounded out. On pass 42's meter, text's ~48 excess switches over random at t = 8 cost at most ~38 µs each, which is about 2 ms against 77 ms. The L3 reading remains the live candidate. A dated note on the claim records this. The PMU cell's `ru_nvcsw` and user/sys split, as pass 42 asks, remain the right additions.
- **For the churn rescue (`input-window-rss-trim-rescue`):** pattern's churn costs +18% of 4T wall under a fixed 128 KiB threshold on this VM. That is the macOS-wheel regime, consistent with passes 41 and 42.
- **No change to `frontier/DECODER.md`:** its "a few ms at most" stands, now on the sleep meter rather than the shootdown arithmetic.

## Caveats

- **Machine:** one VM, with virtualised IPIs and no PMU or lock tracing; 30 rounds; 20-60 ms processes.
- **IPI counts:** machine-wide, so other processes add noise. The floor is low (6 under big on pattern).
- **Text's bound:** it rests on wall being flat across a 97-switch swing. That is a per-switch upper bound, not a mechanism.
- **Not shown:** that L3 misses cause text's cliff. Only that the kernel alternative is small.
