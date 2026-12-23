# What a different schedule could save on the direct `decode_parallel` route

Research only, on v0.5.35 (`0164e72d`). No `src/` change is proposed. Timings are from a 4-vCPU VM unless a
line says i9. The i9 figures are a new reading of the archived `output-reuse/run-20261222T210833Z` rows, not a new run.

## The bound: 3% of the call is serial or idle

`i9_gap.py` takes each call's time minus its CPU time divided by its workers. What is left is time in
which some worker had nothing to do: the serial steps, start-up, stragglers. Medians, i9-10900K, first call:

| corpus | workers | call, ms | serial or idle, ms | share | same, scratch kept alive |
|---|--:|--:|--:|--:|--:|
| Wikidata x4 | 10 | 136.5 | 4.2 | 3.1% | 2.2 |
| 1,200 distinct blocks | 10 | 232.2 | 6.8 | 2.9% | 2.8 |
| text x8 (63.5 MB) | 8 | 63.5 | 5.2 | 8.2% | not run |
| text (7.9 MB) | 8 | 13.9 | 5.2 | 37% | not run |

So a schedule that leaves each block's CPU work alone can take at most about 3% off either Wikidata call.
83.88 ms (10 GB/s) is 39% below 136.5. The rest has to come from CPU work: 1,068 ms user and 250 ms system
on x4. Small files are different: there the idle share is large, because text has few blocks for eight workers.

## Which orderings are necessary

| ordering today | necessary? | what removing it gave |
|---|---|---|
| a block is placed after every earlier block is *inverted* | No. Only earlier *lengths* are needed, and `edited_length` already has them before the chase. | On x4, blocks of 64 KiB or more finished by another worker fell from 290 to 122 of 932. Wall 0.987 [0.958, 1.019]; distinct 1.001 [0.971, 1.030]. |
| a block may be finished by a worker that did not build it | No, given lengths. Bound by an oracle that is told every length. | Wall 0.969 [0.938, 1.001] on x4, 1.004 [0.971, 1.038] on distinct. An A/A copy gave 0.993 and 1.005. |
| the whole input is searched for block starts first | No. Each Huffman decode ends at the next start. | Not built. The whole pre-pass is 4.8 ms of 443 at 4 workers (1.1%), 3.5 of 284 on distinct (1.2%). |
| the caller frees all scratch after the join | No. A worker's scratch is dead once no block is left to plan. | Built and tested: **STOP**, below. |
| up to four blocks per worker wait in buffers | Partly: a window of one starves the pool (1.267 of the wall on x4). | Ten workers, x4: 44 buffers to 15 removes 27% of the scratch pages (14,826 to 10,876). |
| blocks are the unit of parallel work | For Huffman and the inverse, yes in practice: the in-block splits are in `frontier/dead-ends.tsv`. | Not repeated. |

The last column's ownership rows are exploratory (24 and 32 rotated rounds, `results/exploratory-ownership.txt`), and
their intervals leave room for effects of about 3 to 6%. This VM's cores have 2 MiB of L2 and a 260 MiB L3 against the
i9's 256 KiB and 20 MiB, so the L3 cost of waiting blocks on the i9 is not measured here.

**Scratch as a whole** is worth at most what keeping it alive saves on the i9: 6 ms on later x4 calls (0.956). Of
that, 27% of the pages is under 2 ms, about 1%, if pages priced it all. That was not built.

## Worker-owned teardown: STOP

The rule and predictions are in `RULE.md`, written before the paired runs. Each worker frees its own scratch, and the
spare buffers one at a time, while the last blocks finish (`candidate.patch`).

The mechanism acts as designed: time after the join falls from 1.24 to 0.22 ms on text and from 1.14 to 0.26 on x1. The call does
not get shorter. First calls, fresh processes, candidate over base:

| pages | corpus | pairs | wall | CPU | A/A wall |
|---|---|--:|---|---|---|
| VM default (16 KiB folios) | text | 120 | 1.007 [0.984, 1.031] | 1.031 [1.013, 1.050] | 1.005 |
| | x1 | 45 | 1.001 [0.971, 1.034] | 1.003 [0.971, 1.035] | 1.005 |
| 4 KiB, as on the i9 | text | 160 | 1.004 [0.984, 1.024] | 1.022 [1.009, 1.036] | 1.005 |
| | x1 | 45 | 1.012 [0.988, 1.037] | 1.006 [0.982, 1.032] | 1.007 |

Text needed an interval below 1 and missed it on both page sizes. My predictions (text 0.93, x1 0.985) were wrong.
CPU rises 2 to 3% on text, so the freeing costs more when workers do it together, and the time comes back
before the join. Where exactly it comes back was not isolated.

One cell did move: text's *second* call on 4 KiB pages, 0.947 [0.928, 0.967]. It is one of eight candidate
cells, it was not the deciding one, and it does not appear on the default pages (1.001). It is not claimed.

## The same result, found twice

#3912 (`epoch-edge-scratch-ownership`) tested the same teardown at the same time, without either of us knowing, and
stopped it too: 1.006 on x4 and 1.002 on x1, with a free release no better (1.005, 0.998). Its replay puts the pool's
idle share at 0.7% on x4 at ten workers. The 3% here is measured on the i9 and also holds start-up, the
pre-pass and the frees, so it is the looser bound.

It leaves one i9 figure unexplained: first calls 2 to 3% faster when scratch is kept. In the archived rows that arm's
serial or idle time is 2.0 ms lower on x4 and 4.0 on distinct blocks, against calls 2.3 and 6.1 ms shorter. That fits the
skipped frees being most of it. It is a comparison of medians, not a test.

## Not established

- Nothing here was run on the i9, and the teardown was not tried at ten real cores.
- The candidate's outputs matched the base by hash on text and x1. It had no B5 review or test-suite run, since it is not proposed.
- The gap treats CPU time as evenly spread. It bounds rescheduling of today's work, not designs that change the work.

## Reproduce

`stage.sh origin/master OUT/base`, `stage.sh origin/master OUT/cand candidate.patch`, then `paired.py`. The ownership and
window arms are `exploratory-arms.patch` with `examples/lfs_probe` and `lfs_calls`; `window_pages.py` counts pages. In
`lfs_calls`, mode 2 has no lengths on a process's first call and equals mode 1; use `lfs_probe` for the oracle.
