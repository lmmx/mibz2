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

## Round 2: does the link side clear 10% once pass1 is included?

Surprise from round 1: wire + chase free saves only 6.5-8%, so the link stages run close to
the cost of copying their answers. The open question was pass1, which queues every thin row.
`oracle.py` mode `pass1` copies the first pass's outputs (queue chunks in `out`, strip records
in `edges`, `First`, `Heads`, `Spill`) from cache; mode `links` makes pass1, wire and chase all
free together. Same protocol, n=9, W=4, paired against the same-binary control `O0`. Raw:
`raw/o3-*.jsonl`.

| oracle | JCC-32B core ratio [min,max] wins | default core ratio [min,max] wins |
|---|---|---|
| OP: pass1 free | 0.9057 [0.869, 1.063] 8/9 | 0.9371 [0.892, 0.994] 9/9 |
| OL: pass1 + wire + chase free | **0.8577 [0.813, 0.930] 9/9** | **0.8513 [0.799, 0.934] 9/9** |
| OI: IET free (repeat of O2) | 0.8622 [0.822, 0.996] 9/9 | 0.8916 [0.756, 1.020] 8/9 |

Reading:
- Every per-link stage free together is worth ~14.5% (both builds). The empty-word share is
  81.6% of links, so the lens's gross ceiling is ~12% **only if E0 rows disappeared from
  pass1 as well**. They cannot: pass1's cost is per run record (76% of thin runs are
  singletons), and every record is read whatever its class. The part an E0 mechanism could
  remove is the wire + chase share, ~5-6.5%.
- And no mechanism removes even that without replacing it. An E0 link carries the one fact
  that cannot be derived more cheaply: which retained row follows (the LF rank restricted to
  retained rows). The cheapest conceivable replacement is the classical one (a scatter to
  build the map, a random read to follow it), which is what wire + chase already are, at
  close to copy cost (O1). The other replacement, not retaining the row, moves it into the
  IET at ~26 ns (a node plus at least one step) per removed link against ~3.6 ns per link.
- The IET-free ceiling repeats at 11-14%. Its empty-word part is cheap (round 1), so the
  remaining IET cost sits in the strip-strip steps, outside this lens.

**Round 2 verdict: the lens is closed at ceiling.** There is no round 3. No surprise points
to a new in-lens mechanism. The one candidate change, making the IET cheap enough to absorb
E0 rows, needs a 5-7x cheaper elimination step (17 ns to <3.6 ns per step), and that belongs
to the strip-strip / contraction lenses, not to empty-word links.

## Summary for ranking

Baseline v0.5.33, Wikidata x4, direct route, VM W=4, in-API core-ms ~1800-2000 (noisy VM:
per-round spread +-5-15%; every ratio is paired per round against a same-binary control).

| idea (one line) | measured ceiling, % of in-API core-ms (default / JCC-32B) | paid result | cost that killed it | what could still be wrong | i9 test it would deserve |
|---|---|---|---|---|---|
| All per-link work free (pass1 + wire + chase), the gross pool for "never materialise links" | 14.9 / 14.2 (OL, 9/9 both) | not prototyped: no mechanism | E0 links carry the LF rank; pass1 is per record, not per link | the cache copy is charged, so true stage cost is a little higher (thread-CPU: 384 ms, ~21%) | none: a ceiling, not a mechanism |
| Empty-word links never wired or chased (E0 share of wire + chase) | ~5-6.5 (0.816 x O1-B: 6.5 / 7.9) | not prototyped | below gate; replacement must recompute the rank at about the same cost | E0 links might be cheaper than average links (no tape lookup in spell), lowering the share | none |
| Never retain E0 rows (give them to the IET as strips) | gross 12 (0.816 x OL); net negative | not run here (recorded STOP: dead-end 139, LIMIT 1->0, +59% C+E) | ~26 ns per row in the IET vs ~3.6 ns per link | a radically cheaper elimination step would change the exchange rate | none |
| Pre-build E0 excision / gap-gap steps free (#3627 R1, ideas 3, 4, 6) | <= ~2 (gap-gap = 16.8% of steps of an IET worth 11-14%; #3627 measured 26-45 ms) | #3627: +2.2% core-ms (discovery +44 ms) | gap-gap steps are cheap (`put(0,0)` returns early) | nothing material | none |
| Implicit gap nodes (#3449 paired-gap, #3629 P0) | <= ~4 (gap share of IET 11-14%) | **default 0.9654 (8/9); JCC-32B 0.9914 [0.909, 1.056] (5/9)**; W=1 0.979 / 0.956 | removes cheap work: gap nodes and gap-involved steps move no bytes; the IET's cost is strip-strip steps | VM spread wider than the 1% effect; i9 alignment differs | i9 paired screen, default and JCC-32B builds, W=10 x4, n >= 9, to settle a 1-3% effect for the construction lenses (cannot reach 10%) |
| Whole IET free (O2/OI, context for other lenses) | 12.0 / 10.5 (O2); 10.8 / 13.8 (OI) | n/a | n/a | n/a | n/a |
| Wire free / chase free alone | 2.4 / 5.5 (wire), 5.6 / 3.4 (chase) | n/a | stages already near copy cost | n/a | n/a |
| pass1 free alone | 6.3 / 9.4 | n/a | per record, class-blind | n/a | n/a |

Untested ideas, ranked by best case (all below the gate): chase skip pointers for E0->E0
chains (<= 5.6%, needs a pointer-jumping pass costing more than the chase), wire+chase fusion
without a links array (<= 4.3%, the target->band lookup is the cost), wire skips E0 bands or
wires in pass1 (<= 3.5%, target rank unknown until the IET), coalesced literal bands at seal
(<= 2%), literal-byte code tape (<= 2%), edited-length skips literals (<= 1%), dual retained
set (0, symmetric), merge E0 rows into same-byte strips (0, already maximal runs). Details in
`IDEAS.md`.

Byte exactness: every timed arm passed VERIFY (two direct calls equal to `mibz2::decode`,
`decode_parallel` equal, 7 malformed inputs with the same `Result` from serial and
parallel) under both builds before timing. No new unsafe code: the oracles are measurement
scaffolding only, and P0 is #3629's safe-Rust helper unchanged.

Reproduce: `stage.sh v0.5.33 DIR`, then `oracle.py DIR` (or `instrument.py` +
`instrument_iet.py` for stage timers), `build.sh DIR`, `run.py OUT ROUNDS W CALLS ARM=BIN[:ENV=V]...`,
`score.py OUT CONTROL`. P0: `stage_3629.py v0.5.33 {Q,P0} DIR`, then copy `driver.rs` to
`DIR/examples/x4dig.rs` and append `dig_direct` to `DIR/src/lib.rs` (as `stage.sh` does).
