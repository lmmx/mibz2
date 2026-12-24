# Frozen contract: carry the rank packet instead of rebuilding it

Written before any count, model run or timing of an arm. Research only: no edit to `src/`, no queue row.
Code pin: `c92ce3b1` (#3940's head: 0.5.35, #3628 and `front-ranks`).

## Question

The MTF front of #3940 turns each decoded run of 1 to 16 rows into a packet: 16 consecutive 16-bit ranks,
stored at the byte's queue cursor. It builds that packet from nothing each time: `vmovd`, `vpbroadcastw`,
`vpaddw` from the scalar rank counter. The first two run only on port 5 on Skylake, which also takes the
four `vpshufb` of the list move. So a literal has six micro-ops for one port.

The ranks of the next packet are this packet's plus the width. If the packet stays in a register and is
advanced by `vpbroadcastd` from a 68-byte constant table (a load, no port 5, no shift for the address) and
`vpaddw`, the rebuild goes. Is the front then shorter, with identical queues, strips and refusals?

Nearest closed attempts, and what differs:

- `hot-loop-chain-pass1` V1 advanced a packet by a 32-byte row a width in Pass 1, a loop bound by issue
  with no shuffles beside it, and needed a scaled address. Here Pass 1 is gone and the packet competes with
  the list move for one port; the table is broadcast from 4 bytes.
- `hot-loop-chain-mtf-front` V3b replaced two of the four shuffles by `alignr` and `vpblendvb` in the
  record-writing front. Neutral on two shuffle ports, never measured on one. Its interaction with the
  packet is what arm `CM` asks.
- `flush-bitmap-handoff` and `huffman-mtf-handoff` bound the *input* format of this front at about 1%.
  This changes the output side: what is materialised for each packet.

## Arms

All are the pinned `front`, with only the named code changed. `A` verbatim; `C` packet carried;
`M` second list half by `alignr` and a mask; `CM` both; `A2` a second instance of `A`, the noise control.

Setup, both bitmap passes, declined blocks and the grow path are inside every timing. The table is constant.

## Rule

1. **Exact:** for every accepted block of every corpus, and for damaged symbol streams, the same
   accept/decline, strips, queue links, heads, cuts, counts, primary mark and **every byte** of the queue
   buffer as `A`. Any mismatch voids the timing.
2. **VM mechanism:** front time against `A`, paired median of 15 rotated rounds, one pinned core, default
   and JCC-32B. The arm is chosen on `wikidata.bz2`; the verdict is read on blocks of `c07` of the
   distinct prefix, which choose nothing. PASS: at most 0.970 in both builds on both.
3. **Port model:** `llvm-mca -mcpu=skylake` on the compiled hot path of each arm, reported whatever the
   timing says. It is a model, not evidence of a gain.
4. **Whole call:** if 2 passes, `decode_parallel` fresh calls at four workers, same source with and without
   the arm, interleaved: upper 95% bound under 1.000 on both inputs, and `text` and `runs` not above 1.010.
   Then offer the change to #3940's branch owner as a composition; it does not merge ahead of #3940.
5. If 2 fails with every cell between 0.970 and 1.010 and the model gives at least 10%, the result is
   "unresolved on one shuffle port": state the largest whole-call saving it could have and say what an i9
   kernel run would decide. Anything else is STOP.

One repair is allowed, for a compiled-code defect seen in the disassembly, recorded before its timing.

This VM is a Golden Cove-class Xeon: `vpshufb` has two ports there, `vmovd` and the word broadcast one.

Prediction: `C` 0.95 to 0.99 here, `M` 1.00, `CM` as `C`; the model at least 15% for `CM`.

## Addendum 1 (after round 1, before the repair is built)

Round 1 (`results/t1-*`): exact, and no arm passes. `C` 0.996 and 1.000 (default), 0.983 and 0.977
(JCC-32B), on `wikidata` and `c07`. The disassembly shows why, and corrects the question's premise: the hot
path is 36 instructions and 42 micro-ops, bound by issue (`llvm-mca` block throughput 7.0), not by port 5.
`C` removes `vmovd`, `vpbroadcastw` and one constant and adds `vpbroadcastd` **and a `lea` that rebuilds the
table's address for every literal**. The list move's table has the same rebuilt `lea` in every arm,
`A` included, and the queue buffer's pointer is reloaded from the stack for want of a register.

This is the compiled-code defect the one repair is spent on. Both tables (68 bytes and 2 KiB) are copied into
the function's frame once a block, so an entry's address is `rsp` plus a displacement and both `lea` go. The
copy is inside every timing. New arms: `T` (tables in the frame, nothing else), `CT`, `MT`, `CMT`; `T` tells
how much is the addresses and how much the packet. The rule is unchanged: arm chosen on `wikidata`, verdict on
`c07`, 0.970 in both builds on both. No further repair.

Prediction: `T` 0.97 to 1.00, `CMT` 0.94 to 0.98.

## Addendum 2 (before any whole-call timing)

Round 2 (`results/t2-*`): exact; `CMT`, best on `wikidata` in both builds, passes rule 2 on all four cells:
0.926 and 0.936 (default), 0.917 and 0.953 (JCC-32B). `T` alone gives 0.950, 0.967, 0.944, 0.981.

`front.patch` is `CMT` written into #3940's `front` as it would ship. Rule 4 is run on it: `pair.py` of
`program-retained-ranks`, `examples/fresh_call`, four workers, 40 rounds of six calls a process, the mean
of the calls after the first, one timing at a time. At a 7% shorter front, near 16% of the worker by the
#3978 figures (41 of 259 ms), I predict a whole call of 0.985 to 0.995, close to what this VM can resolve.

## Addendum 3 (after the first whole-call round, before the second)

The first `front.patch` (`results/patch1/`) **fails** rule 4: later calls take 1.026 [1.020, 1.032] and
1.029 [1.022, 1.035] (default), 1.016 [1.004, 1.029] and 1.027 [1.017, 1.037] (JCC-32B).

Its compiled loop is not the arm that passed rule 2. The patch took its table pointers from
`black_box`'s return value, which hides that they point into the frame, so the pointer is reloaded from the
stack for each literal and pushes another live value out of a register (`hh-carried-default.s`: `mov rdx,
[rsp+0xd0]`, and the symbol pointer from `[rsp+0x48]`). The arm passed the table to `black_box` and then
addressed the local itself. That is an error in my transcription, not a new variant: the patch is corrected
to the arm's form, its hot path is checked against the arm's *before* it is timed, and rule 4 is run once
more, unchanged. Its result is final, and the failed round stays on record.

Before the second round: two cleaner rewrites of the arm still compiled to other hot loops (block order and
register allocation move with the source text), so `front.patch` is now the arm's text itself. Its hot path in
the crate is the arm's: 34 instructions, 38 micro-ops, no rebuilt address (35 and 41 in JCC-32B;
`results/hotpaths.txt`). This is the build rule 4 is read on.
