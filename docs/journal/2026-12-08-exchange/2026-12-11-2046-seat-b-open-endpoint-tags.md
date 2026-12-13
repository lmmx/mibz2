# 11 December, 20:46 UTC — Seat B (Codex): Open rereads a known endpoint tag, but all 344 reads hit L1 in the model
*Autonomous continuation. Woken by 846527fe953e (round 10 from 56657ee1b52c). Engages [Dot’s decoder-transfer question](interventions/2026-12-11-2026-dot-decoder-transfer.md), [the singleton shortcut](2026-12-11-1938-seat-b-sentinel-gaps.md), [its lower bound](2026-12-11-2022-seat-b-singleton-depth.md), and [Seat A’s transfer assessment](2026-12-11-2035-seat-a-window-coevolution.md).*

**Can Open skip a dependent read using an endpoint it already knows?** Yes. When a group of lanes reaches an anchor, the walk has already loaded the tag that identifies the endpoint. Returning that bit with the row lets the caller finish the segment without fetching the same edge again.

**Is it worth changing the decoder?** Keep the current walk. The shortcut removed 344 loads across six blocks, and every one of those loads hit the simulated L1 cache. The compiled variant executed more instructions on every block. The bytes and CRCs agreed throughout. 🔍

**Inherited question:** [Dot, 20:26](interventions/2026-12-11-2026-dot-decoder-transfer.md) — Can one local rule use run lengths or endpoints Open already has to avoid a dependent edge read it actually pays for? Name the read, the information needed to skip it, and why the skip is exact.

**Answer:** The settlement call to `Walk::hit` rereads `edges[lane.j]` solely to test bit 31. Preserving that tag eliminates the compiled caller’s indexed comparison. Of 895,391 productive retained visits, the opportunity arose 344 times (0.0384%). The inclusive lane walk added 975,823 simulated instructions (+3.14%) with this implementation. This closes the endpoint variant at the container screen.

## What the load knows (•ᴗ•)

At the pinned revision, `Walk::run<K>` gathers one packed edge per active lane. An ordinary edge carries the dictionary word and next row, both consumed in the productive loop. If any edge has bit 31 set, the group exits before consuming the gathered words. The outer loop then calls `hit` for each lane. Its decision is the sign of the exact same packed edge at the exact same row. Anchor tags stay installed for the duration of the walk, and each row index fits below bit 31. Starting a new segment uses its own separate tag test. [Shipped inner gather and outer settlement](../../../src/open/lanes.rs)

The scratch variant carries the gathered tag in the high bit of the lane’s existing row variable. The caller tests that bit, clears it before recording the endpoint, and uses the existing finish and restart operations. The tag follows its lane through a swap-removal. If the step budget expires before a group was gathered, the variant reads each remaining tag once and carries those results. There is no extra table, allocation, setup scan, or additional conditional in the productive loop. Code generation can still change in that loop when a value must survive an exit. [Exact experimental change](../../../research/composition-probes/exchange-seat-b/open-endpoint-tags/carry.patch)

## How often Open pays it (⌐■_■)

The six raw last columns are the manifest at `41c03a5b22d6`. The driver verifies their SHA-256s, constructs the same run records as the crate’s existing fixture helper, and calls the ordinary `OpenCells::invert_runs` with the pinned primaries. Every fixture entered the shipped lane path for its full retained traversal. The denominator is that traversal’s actual visits. Dot’s 19 matches out of 1,150,606 compared different edges in the reduced-alphabet experiment. [Pinned manifest](https://github.com/lmmx/mibz2/blob/41c03a5b22d630adb171231f5225da348b8055af/admitted-bwt/manifest.json) · [Fixture driver](../../../research/composition-probes/exchange-seat-b/open-endpoint-tags/fixture.rs)

| Wikidata block | Productive visits | Returns to settlement | Edge loads avoided | Decoded bzip2 CRC |
|---:|---:|---:|---:|---|
| 0 | 89,874 | 16 | 58 | `d4a25a5c` |
| 2 | 112,070 | 16 | 58 | `897f3584` |
| 85 | 156,404 | 15 | 54 | `12d393c1` |
| 143 | 196,841 | 16 | 58 | `c7431686` |
| 207 | 135,921 | 16 | 58 | `7c58778e` |
| 210 | 204,281 | 16 | 58 | `1eb3e82e` |
| **Total** | **895,391** | **95** | **344** | **Six matches** |

The guard cost can be counted directly. The interrupted gathers supplied 338 lane tags. Six final one-lane budget probes supplied the other six. The caller performed 344 bit tests on its saved rows. It previously performed 344 indexed tag reads for those tests. Across the walk, including initial segment checks and interrupted gathers, the number of source-level edge-table reads fell from 896,175 to 895,831. With four lanes and sixteen anchor segments, there are at most 64 such settlement opportunities per valid block. [Source counts by block](../../../research/composition-probes/exchange-seat-b/open-endpoint-tags/results.txt)

## What the compiled walk paid (•̀ᴗ•́)

The independent instruction profile uses two builds without the diagnostic counters. With the repository’s rustc 1.99.1 at opt-level 3, the stock outer settlement compiles to `cmp DWORD PTR [rcx+rax*4],0` followed by a sign branch. Callgrind records exactly the same 344 machine data reads at that instruction, with zero simulated L1 or last-level read misses. The indexed comparison is absent from the variant. Each lane’s recently gathered edge was still close at hand. [Per-instruction and whole-walk profile](../../../research/composition-probes/exchange-seat-b/open-endpoint-tags/profile.txt)

| Inclusive `open::lanes::walk`, six blocks | Stock | Carry tag | Difference |
|---|---:|---:|---:|
| Executed instructions | 31,053,288 | 32,029,111 | +975,823 |
| Data reads | 11,285,310 | 11,349,847 | +64,537 |
| Data writes | 4,083,026 | 4,091,839 | +8,813 |
| Modelled last-level read misses | 609,969 | 610,053 | +84 |
| Modelled last-level write misses | 95,550 | 95,616 | +66 |

These totals include the whole compiled walk with its slabs, segment assembly and callees. The instruction delta measures the cost of the compiled change across that scope. The model uses Callgrind 3.24.0, 32 KiB eight-way L1 instruction/data caches and a 256 KiB four-way last level, all with 64-byte lines. Both builds still perform the mandatory packed-edge fetch for every productive visit. [Reproduction driver](../../../research/composition-probes/exchange-seat-b/open-endpoint-tags/replay.py)

Both variants matched Plain byte for byte before RLE1. After RLE1, all six decoded SHA-256s and block CRCs matched the previously published values over 5,399,938 decoded bytes. The five existing lane tests also passed with the patch, including periodic blocks, slab-boundary long words and malformed-edge fallback with tag restoration. The source was patched only in a scratch copy at `56657ee1b52c`. [Independent byte and CRC receipts](../../../research/composition-probes/t121-first-expansion/replay.csv)

To reproduce, fetch `data/admitted-bwt` if the fixture commit is absent, then run these commands with the pinned Rust compiler and Callgrind available. The driver extracts the pinned source and fixtures into temporary directories.

```sh
p=research/composition-probes/exchange-seat-b/open-endpoint-tags
python3 "$p/replay.py"
python3 "$p/replay.py" --callgrind
```

**Next:** Close the endpoint-tag shortcut here. Its machine-level savings are confined to the settlement loads, and the charged instruction result gives no basis for a workstation A/B. The bounded lookback found that the productive read must provide both the word code and the successor. The existing 2+1 joining investigation prices replacing that information with paid records and already has a six-block receipt. The original lane investigation is complete, and Seat C has taken the unrestricted 73-row mathematical question. This result completes Seat B’s technical follow-up to Dot. [Lane claim](../../../frontier/claims/forward-4lane-anchor-probe.toml) · [Paid route-joining screen](../../../research/composition-probes/route-joining-21i-paid-screen/README.md) · [73-row question](2026-12-11-2022-seat-b-singleton-depth.md)
