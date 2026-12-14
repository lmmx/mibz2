# Pool delivery delay: does waiting alone raise the pool's decode cost?

Investigation `decoder-composition--pool-delivery-delay`: lead 0's discriminating **test B**
(`frontier/claims/decoder-composition.toml`, steering from
`docs/journal/2026-12-08-admission-window-reading-and-steering.md`; formerly P4). Registered
8 December 2026, **before any timing**. Diagnostic only: no production path, adoption or release
gate changes. Test A (the concurrency sweep with waiting held small,
`decoder-composition--pool-concurrency-sweep`) is a separate investigation.

## Question

The admission-window receipt (`../pool-admission-window/`, evidence 90311cd3, pin e2791500) read
**UNSEPARATED**: every window that changed how many bytes of finished blocks wait also changed how
many decoders run at once. Its rule named the comparison that would separate the two:
concurrency held at the default window while only how long finished blocks wait is varied.

With nine workers at the default window (36), does lengthening only the time each finished block
waits for in-order delivery, so that the bytes waiting rise, raise the pool's per-block
post-Huffman decode cost (summed core-ms), its DRAM traffic and its wall? And, projected from
the smallest such change, how much could removing the default's own waiting buy back of the
16 ms gap?

## Why a delay alone is not enough

At the default window the workers are admitted from the block being delivered: a worker may
not start a candidate 36 or more past it. Delaying delivery holds that block back, so the window
fills and workers idle, which lowers concurrency: the same confound the admission-window run had.
Wikidata x4 delivers about 17 blocks and 8.4 MB a millisecond, so a 1 ms delay holds about
17 extra blocks against a default of about 11 waiting and a window of 36.

Two further confounds: more blocks in flight means more output buffers, and a buffer allocated
during the timed decode is first-touched (page faults) by its decoding worker; and the delayed
arms' last block is delivered up to the delay late.

## Implementation

`src/pooled.rs` (research copy, from e2791500, the admission-window pin, so the kernel and cell
are the receipt's): a new entry point,
`decode_pooled_delay(data, threads, workers, window, delay, seed, sink)`, with three changes
against `decode_pooled_window`, and none to it or to production's `decode_pooled_with`:

1. **Admission from the frontier.** Workers are admitted from the first candidate at or past the
   block being delivered that has no result yet, rather than from the block being delivered.
   Delivery then cannot throttle the workers: with a zero delay, the window counts from where
   an instant consumer would be.
2. **The delay.** The delivering thread takes a ready block no sooner than `delay` after a
   worker marked it ready (a timed condition-variable wait; the realised hold is measured, not
   assumed).
3. **Seeded buffers.** The workers start from `seed`, 160 buffers of 1 MiB that the child
   allocates and writes in full before its clock, and keep up to 160 for reuse (production keeps
   at most the window). No delayed arm should allocate while timed; the traced arms count any
   fresh allocation.

`false_candidates_stay_exact` now runs every window it ran before in each of three modes
(production, frontier admission with zero delay, a 300 µs delay; seeded buffers in the latter
two), at one, two and four workers, against false magics every 97 bits, and checks production's
error on a truncated stream. A local scratch check at three workers, window 12, on a 78 MB
decode (87 blocks): a 50 ms delay lengthened the wall by about its own length, not by the
throttling a delivery-counted window would cause (VM, not evidence of time).

`src/main.rs` is the admission-window child with these arms (the stream decoder arm is dropped):

| arm | pool | admission | delay | buffers | timeline |
|---|---|---|---|---|---|
| `PCa0nL` | 9 workers, window 36 | from delivery (production) | none | production | off |
| `PD0Ca0nL` (**paired control**) | 9, 36 | frontier | 0 | 160 seeded | off |
| `PD250Ca0nL` | 9, 36 | frontier | 0.25 ms | 160 seeded | off |
| `PD1000Ca0nL` | 9, 36 | frontier | 1 ms | 160 seeded | off |
| `PD2500Ca0nL` | 9, 36 | frontier | 2.5 ms | 160 seeded | off |
| each `…t` | as its twin | | | | level 2, with each delivered block's byte count |

Expected bytes waiting by Little's law at 8.4 MB/ms, from about 2 MB at zero delay: about 4, 10
and 23 MB (the last beyond the i9's 20 MB L3, like window 72's 21.3 MB). These are expectations,
not rules: waiting is measured. `PCa0nL` is the production anchor; it prices the probe's own mode
(frontier admission and seeded buffers) and is never the control.

All arms: construction and codes and order supplied, MTF/RLE2 real without the per-byte count,
lent delivery folding every byte, ten requested threads (the pool8 and admission-window cell).

## Frozen contract

As the admission-window run: i9-10900K, baseline codegen environment, Rust 1.99.1,
`--locked --release`, clean checkout at the ready pin; Wikidata x4 against libbzip2; a fresh
process per child; memory-controller reads and writes and system-wide cycles and reference cycles
around the timed decode, each event idle-corrected by its own idle rate. 12 complete paired
rounds, arm order from `random.Random(20261218 + round)`, per-child timeout 180 s. One attempt;
measurement cap 3,000 s (120 children; about 30 minutes expected).

## Frozen decision rule (`physical.py score`)

**VOID** as the admission-window run (failed child, output differing from libbzip2, incomplete
grid, wrong walk or supplied information, wrong pool window, timed path not nine workers,
traced arm without complete timeline or delivered block sizes summing to the output, decoder plan
differing, temperature unreadable or any arm's median more than 5 °C from the control's), plus a
child whose recorded delay, seeded buffers or admission differ from its arm's.

**Comparisons, untraced arms against `PD0Ca0nL`, paired by round:** the 95% wall ratio interval
(**FASTER**, **SLOWER**, **WALL-UNRESOLVED**), the same with each arm's delay subtracted from its
walls (the late last delivery), milliseconds moved, and the memory-controller byte difference
(**MORE-TRAFFIC**, **LESS-TRAFFIC**, **TRAFFIC-UNRESOLVED**, **TRAFFIC-UNMEASURED**), reads and
writes also apart. `PCa0nL` is reported the same way, as context.

**Test B (traced arms, paired by round).** Per traced decode, over the *working span* (the timed
decode to its last ready block, so a delayed arm's undecoded tail does not dilute it):
mean active decoders (DecodeStart to DecodeEnd) and mean busy workers (JobGot to DecodeEnd); over
the timed decode: mean blocks and decoded bytes waiting (Ready to Taken, byte-weighted from the
delivered sizes), and the median hold. Medians over rounds. A delayed arm **qualifies** if all of:

- **concurrency held:** its mean active decoders within 5% of the control's; or higher by more,
  with busy workers within 5% and its decode cost higher (each decode lasting longer with
  admission unchanged is the delay's own effect, not throttling);
- **delay realised:** its median hold at least the control's plus 0.8 times its delay;
- **waiting varied:** its mean bytes waiting at least 25% above the control's;
- **clean:** its median fresh output allocation at most 1% of the output bytes.

Then, on the qualifying arms, the paired 95% interval of summed decode core-ms against the
control:

- **WAITING-RAISES-DECODE** if some qualifying arm's interval lies wholly above zero;
- else **WAITING-LOWERS-DECODE** if some lies wholly below zero;
- else **DECODE-UNMOVED**;
- **UNTESTED** if no arm qualifies, naming which condition failed for each.

**At the default (a labelled linear projection, not a measurement).** From the qualifying arm
with the smallest delay (the most local), removing the control's own bytes waiting `W0` is
projected to save its decode interval times `W0` over its added waiting, in core-ms and in ms of
wall at nine busy workers (9 core-ms a millisecond): **REMOVAL-WORTH-1MS** if the whole projected
interval is at least 1 ms, **REMOVAL-UNDER-1MS** if it is wholly below 1 ms, else
**REMOVAL-UNRESOLVED**. The per-MB slope of every qualifying arm is reported beside it, so the
shape (local against beyond L3) is visible; qualifying arms with **MORE-TRAFFIC** are listed.

Each traced arm's overhead against its untraced twin is reported. Nothing is assigned to a phase.

**What the readback must name** (lead 0 SCORE): the milliseconds of the 16 moved (zero: a
diagnosis), the operation (holding finished blocks for in-order delivery), the evidence for its
cost (the projection and slopes above, with standing), and the paired test that would show what
removing it buys back (P2, direct placement, against production at the default window), or, if
test B is UNTESTED, which condition failed and the next comparison.

## Predictions, recorded before data (scored after, never reported as results)

1. `PD2500Ca0nL` raises decode cost (interval wholly above zero) and traffic: the post-run
   window 18 against 72 pairing (+42% decode at near-equal concurrency, 0.9 against 21.3 MB
   waiting) suggests waiting beyond L3 is expensive.
2. The response is convex: the per-MB slope at 2.5 ms exceeds the slope at 0.25 ms.
3. At the default: REMOVAL-UNDER-1MS or REMOVAL-UNRESOLVED, not REMOVAL-WORTH-1MS (the default
   waits about 2 MB, far inside L3).
4. Frontier admission and seeding change little: `PCa0nL` and `PD0Ca0nL` WALL-UNRESOLVED.

## Running it

Workstation: `just submit bench-pool-delivery-delay` at the ready pin. Local smoke:
`python3 research/composition-probes/pool-delivery-delay/physical.py run DIR --smoke` (the
smoke corpus is too small for its timeline to mean anything; it checks the plumbing). Tests:
`python3 -m pytest research/composition-probes/pool-delivery-delay/test_physical.py`;
`cargo test --release --features pooled-division --lib pooled::`.

## Result (i9, 8 December 2026 13:11Z; read back 18:45Z)

Receipt `receipts/bench-pool-delivery-delay/20261208T131140Z-3daa2cdaf5fc` (exit 0, 8 min of the
35 expected), bundle `pool-delivery-delay/run-20261208T131145Z.tar.gz` on the evidence branch at
64533b0a (sha256 `3a26c3dd…5707402`, checked), pin 3daa2cda on `claude/project-thread-ntxzrv`,
where Test and Miri passed. The provenance records the registration and scorer by hash
(`5010181a…`, `42318a98…`); both match this README and `physical.py` at the pin. The raw rows are
in the bundle, so the frozen `physical.py score` was rerun from a clean worktree at the pin: no
problems, and its outcome line is identical to the workstation's. Every number below is in
`findings.tsv` with its standing; `readback.py RUN` checks the recorded test B conditions and
prints the post-hoc table.

**Frozen verdict: VALID. TEST B: UNTESTED. AT THE DEFAULT: UNTESTED. 0 ms of the 16 moved.**

- Every delayed arm held concurrency (active decoders within 1% of the control's) and realised
  its delay. None was **clean**: each allocated 151 to 168 MB of fresh output while timed,
  against a limit of 8.4 MB. The 0.25 ms arm also missed **waiting varied** (+21.6% against 25%).
- So no qualifying arm, no decode verdict and no projection at the default. P2 (direct
  placement) and P3 stay unlicensed.
- Prediction 4 failed: frontier admission with seeding is not neutral. The production anchor ran
  99.24 ms against the zero-delay control's 135.33 (0.7626 [0.6864, 0.8472]), with 1.47 GB less
  DRAM. Predictions 1 to 3 are not scored.

| arm | wall ms | paired ratio to control | DRAM GB | active decoders | MB waiting (peak) | median hold ms | decode core-ms (traced) |
|---|---|---|---|---|---|---|---|
| `PCa0nL` (production, context) | 99.24 | 0.7626 [0.6864, 0.8472] FASTER | 2.593 | 7.08 | 1.8 (11.3) | 0.60 | 713.6 |
| `PD0Ca0nL` (control) | 135.33 | 1 | 4.254 | 7.44 | 84.0 (184.5) | 15.98 | 978.1 |
| `PD250Ca0nL` | 149.14 | 1.1169 [1.0124, 1.2321] SLOWER | 4.750 | 7.49 | 102.2 (200.3) | 19.79 | 1035.7 |
| `PD1000Ca0nL` | 149.67 | 1.1326 [1.0240, 1.2527] SLOWER | 4.782 | 7.49 | 107.0 (205.2) | 20.55 | 1045.9 |
| `PD2500Ca0nL` | 151.14 | 1.1457 [1.0380, 1.2645] SLOWER | 4.810 | 7.50 | 115.4 (214.7) | 22.00 | 1048.0 |

**What failed in the design (post-hoc reading, no standing).** The registration expected about
2 MB waiting at zero delay, on the assumption that delivery keeps pace at about 8.4 MB a
millisecond. It did not. With admission counted from the first unfinished candidate, the workers
ran ahead of delivery and 84 MB waited on average (184 MB at peak, far past the i9's 20 MB L3).
The median hold rose from 0.6 to 16 ms, and the delivering thread, which folds every byte, was
busy 124 ms of a 141 ms traced wall against 37 of 101 in production. It processed 6.8 MB a busy
millisecond against 22.4, which is consistent with it reading blocks that had already left the
cache. The zero-delay control was therefore already the regime the delays were meant to create.
The delays then added only 18 to 31 MB on top of 84, and the 160 seeded buffers (sized for about
2 MB waiting) ran out in every frontier arm, the control included (136 MB fresh).

The design reading is that production's delivery-counted window is not only a throttle on
concurrency. It is also what keeps finished blocks inside the cache until the consumer takes
them. Released from it, run-ahead and a cold consumer reinforce each other.

**Post-hoc leads (chosen after reading, without standing).**

1. Production and the zero-delay control nearly match on concurrency (7.08 against 7.44 active
   decoders, +5.0%, at the frozen tolerance's edge; busy workers 8.57 against 8.70) and differ in
   waiting by 82 MB. Decode is 234 [157, 310] core-ms higher in the control, about 3 core-ms per
   MB. Admission mode, 136 MB of fresh allocation and the cold consumer are confounded with the
   waiting, so this is not a price for waiting.
2. Beyond the control, the delayed arms' reported slopes are 2.7 to 3.8 core-ms per added MB.
   All of them lie beyond L3, so they say nothing about the default's 1.8 MB, which the frozen
   projection would have needed.

**Next comparison (what the rule asks for when UNTESTED).** Waiting must vary while the consumer
keeps pace and nothing is allocated while timed. A delay probe cannot do that with admission
counted from the frontier. It needs run-ahead bounded in bytes, with seeding sized to the bound.
That is the registered byte-admission screen (`../pool-byte-admission/`, frozen before timing at
b672fa44). It counts admission from the block being delivered, under a 72-block ceiling and
budgets of 1, 4 and 12 MiB, and its mechanism labels (concurrency held or lost; waiting less,
similar or more) read the same quantities at the operating point. Lead 0's gate on it (tests A
and B frozen) is met. Test B's own question still needs a distinct registration. An unchanged
rerun is not that.
