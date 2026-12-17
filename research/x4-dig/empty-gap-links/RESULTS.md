# x4-dig lens 3: `empty-gap-links` — results

Owner direction run 20261217T204856Z-ac351a, lens 3 of 8. Research only: staged copies of
`v0.5.33` (3271d52f660922c0d5d08856b407fa67e069f665), no `src/` change on master, no i9 or
workstation runs.

**Setup.** Corpus: 4 x `corpora/wikidata.bz2` (x1 SHA-256 82f65ace…29915, 838,800,784 B
decoded). The VM's `decode_parallel` does not take the i9's direct route (its admission,
`parallel::pool_workers_here`, is i9-topology only), so every arm calls that route itself
(`dig_direct` = `placed::contiguous::budget::attempt_budget(data, W, MAX_OUTPUT)`, added by
`stage.sh`). `driver.rs` checks two direct calls byte for byte against `mibz2::decode`, the
public `decode_parallel` too, and 7 malformed inputs (4 truncations, 3 bit flips: identical
`Result` from serial and parallel, and any direct result equal to serial). Timing: `run.py`,
fresh process per arm per round, arms rotated each round, one untimed warm call then 3 timed
calls, the process median is the sample; in-API core-ms = getrusage user+sys around the call.
Host: 4-vCPU VM, Intel Xeon @ 2.10 GHz, rustc 1.99.1. Builds: default and JCC-32B
(`-x86-align-branch-boundary=32 -x86-align-branch=fused+jcc+jmp`). W=4 unless stated.

## Round 1

### What the lens is made of (counts and stage CPU, `raw/attribution-w4-jcc.txt`)

- Retained rows (links) m = 106.3M on x4. Empty-word links (target in E0 = R n B, literal
  code) 86.7M (81.6%); E0 -> E0 links 76.9M (72.3%, #3627).
- IET nodes 7.21M: gap nodes (every one empty-word) 4.19M (58%), strip nodes 3.02M.
- Elimination steps 10.68M: gap-gap (`put(0,0)`, the E0 steps) 1.79M (16.8%), gap-strip
  1.12M, strip-gap 1.18M, strip-strip 6.59M (61.7%).
- Bands 3.31M; literal (empty-word) bands 1.84M (55%).
- Thread-CPU per stage, W=4, ~1850 in-API core-ms: item (Huffman) 206, front 161, pass1 160,
  IET (build ~63 + elimination ~178 + seal ~60) 303, wire 79, edited 22, chase 145, emit 691.
  Per-link work (pass1 + wire + chase) is ~3.6 ns a link; an elimination step is ~17 ns and a
  node build ~9 ns.

The lens's gross pool: if every empty-word link and node vanished with nothing in their place,
~0.8 x (pass1 + wire + chase) + gap share of the IET = ~310 + ~100 core-ms (~22%). The
question is whether any mechanism removes them without moving the work.

### Idea list

`IDEAS.md`: 15 mechanisms with best cases. Ranked by gross best case: never retain E0 (17%,
net negative), contract E0 chains (15%, no mechanism without walking), chase skip pointers
(5.6%), implicit gap nodes (5.4%), wire+chase fusion (4.3%), wire skips E0 bands / wire in
pass1 (3.5%), pre-build E0 excision (#3627: 2.4% with free discovery), coalesced literal
bands / literal-byte tape (2%), tape-free empty steps / edited skips literals (1%), dual
retained set / merge into same-byte strips (0).

### Oracle ceilings (answer supplied free from a per-block cache filled by the warm call; the copy is charged)

`oracle.py`. Ratio = paired per-round median of arm / same-binary control `O0` (the oracle
code compiled in, inactive), so code layout is matched. Raw: `raw/o1-*.jsonl`, `raw/o2-*.jsonl`.

| oracle | what is free | JCC-32B core ratio [min,max] wins | default core ratio | n | covers ideas |
|---|---|---|---|---:|---|
| O1-W | wire (links array copied) | 0.9455 [0.882,1.158] 6/7 | 0.9758 [0.916,1.087] 5/7 | 7 | 8, 9, 15 |
| O1-C | chase (page tape copied) | 0.9656 [0.894,1.180] 5/7 | 0.9445 [0.841,1.033] 5/7 | 7 | 10, 11 |
| O1-B | wire + chase | 0.9247 [0.793,1.101] 5/7 | 0.9631 [0.894,1.004] 6/7 | 7 | 1, 2, 11, 15 (downstream part) |
| O1-B (rerun) | wire + chase | 0.9211 [0.865,0.953] 9/9 | 0.9351 [0.900,0.966] 9/9 | 9 | |
| O2 | whole IET (build + elimination; tape and arena copied) | **0.8951 [0.867,0.918] 9/9** | **0.8797 [0.853,0.905] 9/9** | 9 | 3, 4, 5, 6 (upper bound) |

Reading:
- **Links side.** Making *every* link free downstream of pass1 (wire and chase both) is worth
  6.5-8% of in-API core-ms. The empty-word share (81.6% of links) is therefore <= ~5-6.5%,
  plus pass1's share (<= ~7% if pass1's per-thin-row queueing vanished too). No mechanism on
  the list removes E0 links from all three stages without walking them: an E0 link's
  information (which retained row comes next) is the LF rank itself. The only way not to
  have the link is not to retain the row, and a non-retained row must enter the IET as a
  strip at >= 1 step (~17 ns) + 1 node (~9 ns) against ~3.6 ns per link (dead-end 139,
  LIMIT 1 -> 0: +59% C+E). **Killed: ideas 1, 2, 8, 9, 10, 11, 15 (ceilings < 10%, or net
  negative by measured exchange rate).**
- **Node side.** The whole IET is worth ~11% (O2). Empty-word work is the cheap part of it:
  gap-gap steps are 16.8% of steps and return from `put` without touching the tape; all
  gap-involved steps are 38%; gap-node builds are ~58% of a ~63 ms build. Upper bound for
  any gap-node mechanism ~4%; for E0-only mechanisms ~2% (agrees with #3627's measured
  26-45 ms downstream saving). **Killed: ideas 3, 4, 6, 7, 14 (ceilings < 10%).** Idea 5
  (implicit gap nodes) has a <= ~4% ceiling; its existing implementation (#3449 paired-gap,
  #3629 P0) was reported as a VM W=4 win of 5.2% API, larger than its own measured W=1 work
  cut (~1%) — the signature of the JCC-32B trap (#3630). Round 1's prototype re-measures it
  under both builds on v0.5.33.
- The surprise: replacing wire + chase with a memcpy of their answers saves only 6.5-8%.
  The link stages already run near copy cost; nothing that keeps a per-link array can save
  much, and anything that removes links must move their rank computation somewhere.

### Round-1 prototype: implicit gap nodes (#3449 paired-gap as #3629 arm P0), paid, on v0.5.33

Idea 5 is the only node-side mechanism with a ceiling above 2%, and it already exists:
#3449's paired-gap construction keeps no gap node in the image list (gaps are paired to the
node that bounds them; `pg_reduce` steps a hole pointer instead of linking gap nodes), and
#3629's P0 hoists one load. #3629 reported P0 at VM W=4 API 0.9483 [0.934, 0.984] (8/9) on
457d32c0, default build only, while its W=1 work cut was ~1%. Restaged here unchanged with
#3629's own `stage.py` (copied as `stage_3629.py`; arms `Q` and `P0` on `v0.5.33`; `XQ`
differs from plain v0.5.33 only in the research entry point), every cost charged (the
paired-gap construction and its fallback). Both arms VERIFY_OK (two direct calls byte-exact,
7 malformed cases agree), default and JCC-32B. Raw: `raw/p0-*.jsonl`.

| build | W | n | XQ core-ms | XP0 core-ms | core ratio [min,max] wins | API ratio |
|---|---:|---:|---:|---:|---|---|
| default | 4 | 9 | 2094.0 | 1985.9 | 0.9654 [0.912, 1.006] 8/9 | 0.9629 |
| JCC-32B | 4 | 9 | 2001.1 | 2033.0 | **0.9914 [0.909, 1.056] 5/9** | 0.9825 |
| default | 1 | 5 | 1685.7 | 1645.2 | 0.9790 [0.966, 1.009] 4/5 | 0.9786 |
| JCC-32B | 1 | 5 | 1770.5 | 1693.0 | 0.9563 [0.913, 1.085] 3/5 | 0.9601 |

**Verdict: below the gate.** Under JCC-32B at W=4 the paired-gap construction is worth about
1% (5/9 wins, spread wider than the effect); the default-build 3.5% at W=4 does not hold.
That fits the ceiling: everything gap nodes cost is ~4% and empty-word steps were never the
expensive ones (`put(0, ·)` returns without touching the tape). **What killed it: the
work it removes is cheap.** Gap nodes are 58% of nodes but a node build is ~9 ns and a
gap-involved step moves no bytes; the IET's cost is the 6.59M strip-strip steps (61.7%) that
concatenate words on the tape, which the lens does not touch. What could still be wrong: the
VM's per-round spread (+-5-9%) is wider than a 1% effect, so the JCC W=4 ratio is "no clear
gain", not "no gain"; the i9's branch alignment differs (#3630), so an i9 screen of P0 under
both builds would settle it at roughly the 1-3% level, which cannot reach this run's 10% goal.
