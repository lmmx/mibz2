# Check: cell-spelling candidate 2, `classtape-shipped-loop` (S2)

Independent adversarial check of S2 from [spelling.md](spelling.md) (inventor commit 60eb267835). S2 keeps the shipped
single-pass loop. The chase writes `pi(c) = 2i` (an i16 value: inline codes have i >= 0, LONG codes i < 0). The slot is
read at `[base + 2i*8]`, so no `shl` is needed. The LONG test is `test/js` on the tape value. Lengths come from a u16 `adv`
table and LONG bytes from pre-validated `src`/`adv`.

**Verdict: marginal** (exact; positive but below the bar; kept for composition only). Charged ceiling **4.53 ms x1**,
realistic **2.49 ms x1** and pessimistic **-0.88 ms x1** on x1. On the held-out regime the ceiling is 6.75-7.11 ms x1
and the realistic saving 3.44-3.72. The bar is 10.58 ms. The mechanism bound is 4.68 ms x1, so no body of this shape
reaches the bar. The inventor's counts and arithmetic reproduce (3.0 / 1.2 / -1.1). Its ceiling is understated
because it does not credit the LONG-path decode or the length branches. Its realistic saving assumes the chase pi
load has a free base register, but all 16 GPRs are live in the chase; I price that case only as pessimistic. Neither
error changes the verdict.

## Witness (build-free; nothing compiled, no capture rebuilt)

| script (all under `INV/synth/C/scripts/`) | command | output |
|---|---|---|
| `spell_s2_check_replay.py` | `python3 spell_s2_check_replay.py --json out/spell_s2_check_replay.json` (8 s) | `out/spell_s2_check_replay.{json,txt}` |
| `spell_s2_check_price.py` | `python3 spell_s2_check_price.py --json out/spell_s2_check_price.json` (reads the PMU bundle with `git show`) | `out/spell_s2_check_price.{json,txt}` |
| `spell_s2_check_asm.py` | `python3 spell_s2_check_asm.py` (objdump, read-only) | `out/spell_s2_check_asm.txt` |
| inventor's `spell_csp_possible.py`, `spell_csp_census.py` | rerun unchanged | see section 1 |

Pins and inputs:
- shipped source `/home/user/scratch/pic/base/src` at 10ffe9de12b6;
- prebuilt base binary `/home/user/scratch/pic/arms/base/target-default/release/examples/pic_call`, sha256 963f35af...a7a4. Its `STAGE.json` pin is 10ffe9de, with no patches. The reference `pic_call-jcc32` has the identical short loop;
- PMU bundle `origin/evidence:long-visit-pmu-i9/run-20261223T001034Z.tar.gz`, sha256 e96f17ea...291b (asserted by the script): 0.5.35 default and jcc32 builds, i9-10900K, one pinned core, warm, 918 counted runs;
- `research/cost-map/results/block-costs.tsv` (233 Open blocks), the 16 captures (`captures/load.py`), and `T.N` / `T.BAR_MS`;
- ms x1 = cycles / 4.881 GHz (map/prices.md:65, :101).

## 1. Counts and the inventor's prices: reproduced

- block-costs, 233 Open blocks:
  - m = 26,567,581 (= T.N m). LONG visits (`long_spells`) = 1,707,792, short = 24,859,789.
  - Dictionary codes (256 + bands_short + bands_long) = 428,515 (1,839.1 a block). bands_long = 106,866, i.e. 24.9% of the codes are LONG.
  - bits: 17 in 186 blocks, 18 in 46, 16 in 1.
  - Worst block: 268 (m 196,841, bits 18), with 3,891 codes (ni 3,006, nl 885).
- Code space: the inventor's own formula, (256 + short + LONG bands) / 2^(31-bits), gives a maximum of **0.475**
  (block 268, bits 18, 3,891 codes), not the inventor's 0.441. I cannot reproduce 0.441; bands without the 256
  literal codes give 0.444. The i16 tape spans [-1,770, 6,010] against [-32,768, 32,767]. It fits with a wide
  margin, so S2 never falls back on x1 for tape range.
- `spell_csp_census.py --json` reproduces `out/spell_csp_census.json` byte for byte.
  - x1 captures: literal 0.8265, short 0.1156 and LONG 0.0579 of visits; mean LONG word 85.8 B.
  - dev captures: LONG 0.0443 of visits; mean 57.7 B.
- `spell_csp_possible.py` prints `ClassTape -> Output True`, `ClassBits -> Output False`, `AdvOnly -> Output False`,
  `Tour -> ClassTape True` and `suite blocks: 4476 max word length: 8`. **The PROVED label is too strong.** The
  T.possible suite contains no word longer than 8 B, so it never exercises the LONG class. It is a non-refutation
  of the relabelling, not a proof of exactness for S2. Section 2 gives the actual evidence.
- PMU, recomputed from the raw counters. These are medians over reps of `count-warm`, the same contrasts as
  `readback_extra.py`:
  - x1 short code: 2.977 cycles, 9.621 uops, 11.55 instructions.
  - LONG visit, real - short: 46.81 cycles and 1.097 mispredicts.
  - Floor (sorted64 - short): 19.44 cycles and 49.72 uops.
  - Ordering (fix64 - sorted64): 20.49 cycles and **0.825 mispredicts**, or 24.8 cycles a mispredict. Of each
    mispredict, 5.98 cycles are recovery and 4.16 are memory stall.
  - Length (real - fix64): 6.88 cycles and 0.206 mispredicts.
  - Held-out corpora c00 and c07: ordering 22.16 and 22.67 cycles (0.909 and 0.930 mispredicts); length mispredicts 0.127 and 0.129.
- The inventor's arithmetic reproduces:
  - shl: 0.31 cycles x 26.57 M = 1.69 ms (printed as 1.71). Entry: 0.825 x 5 x 1.708 M = 1.443 ms. Chase:
    0.1 cycles x 26.57 M = 0.544 ms. Tables: 2 cycles x 428,515 = 0.176 ms.
  - Ceiling 1.71 + 1.44 - 0.15 = 3.0. Realistic 0.7 x 1.71 + 0.5 x 1.44 - 0.544 - 0.176 = 1.20.
  - **The shl credit is on the wrong population.** A LONG code's `shl` is part of the LONG path, so the credit
    belongs on the 24.86 M short codes (1.58 ms at ceiling). The LONG codes' share is in the LONG item below.

## 2. Exactness: no counterexample (CHECKED)

`spell_s2_check_replay.py` replays the shipped code byte for byte and compares it with S2 under the same control
decisions. The shipped side covers:
- `Program::emit`: each page gets `dst.get_mut(d..)`, as in program.rs:139-181;
- `spell_program_page` (out_tail_tour.rs:818-879): the `cnt*16 <= dst_len` gate, the `ChunkHit::Long` exit with its
  exact copy and the re-gate, and the exact tail;
- `spell_inline_long_body::<true>` (:465-521): an unconditional 16 B slot store, `end > end_max` and
  `end + (cnt-p-1)*16 > limit`;
- `long_word`'s slice check.

Every write is asserted to lie inside the page's dst slice. Two S2 class rules are replayed: `flag`, where the class
is `widths[c] == 255` (faithful to shipped), and `len`, where the class is length > 16.

- **Captures**, 16 of 16 (8 x1, 8 dev):
  - Model: tour words in output order, a production-like interned dictionary, and pages of 256 codes inside the 96
    retained-rank segments, against the block's exact output slice.
  - Result: the shipped path is exact on all 16. S2 under the `flag` rule is identical in final bytes, including
    overshoot garbage, and in write count on 16 of 16; S2 under the `len` rule is identical in bytes on 16 of 16.
  - Up to 4,824 codes and 2,009 LONG codes a block; words up to 1,607 B.
- **Exhaustive bounded domain:**
  - Sequences: every sequence of up to 4 codes over 15 codes. The set includes count-only inline length 0,
    lengths 1, 2, 15 and 16, LONG-flagged words of 0, 1, 15 and 16 B (RLE1-edited shapes), LONG words of 17, 33, 64,
    65 and 300 B, and a literal.
  - Limits: 13 dst limits per sequence, from below the true length (both sides must refuse) through the tight end and
    the 16 B reservation to slack.
  - Cases: 584,613 page cases, plus 108,480 two-page emit cases.
  - Result: **0 mismatches** under either rule and 0 write-pattern differences under the `flag` rule. 71,469 cases
    refuse identically.
  - The shipped edge paths were exercised: 129,831 `ChunkHit::Long` exits, 782,896 exact-tail codes and 149,048 slow
    pages. The captures add 2 exits, 50 slow pages and 10,779 tail codes.
- **Chase side** (233 x1 blocks):
  - pi is injective on codes, and the stop sentinel maps to an odd value, so it cannot collide with a code.
  - The i16 range holds.
  - The capture refusal `widths.len() > stop` is unchanged.
  - A pi collision would make `taken != m`, which is a refusal, not corruption.
- **Renaming argument:** S2 changes no predicate outcome. LONG holds exactly when `widths[c] == 255`, which holds
  exactly when `pi(c) < 0`. Slot bytes, advances and LONG bytes are equal under the bijection, so every store and
  every exit decision is the same.
- **Production invariant:** in production every LONG code has more than 16 B, so the two class rules coincide.
  Seal assigns LONG only when height >= 16, i.e. length >= 17 (endpoint/compact_flat.rs:540-569), and RLE1 edits
  re-class by `elen <= INLINE` (interval_rle.rs:683-696).
- **Unaffected:** CRC tiles (folded over final `[at, d)`), RLE1 and first touch are unchanged, because the write
  pattern is identical.
- **Obligations (not counterexamples):**
  - B5: S2 indexes the adv/descriptor tables at negative offsets. They must be validated at capture, carry SAFETY
    comments, and the table base must not alias.
  - A LONG word over 65,535 B needs an adv sentinel or the shipped fallback, because the shipped `long_slot` is u32.
    None occurs in the 16 captures (maximum 1,607 B). The 233-block maximum is not recorded, which is UNKNOWN but
    inconsequential: the result is a refusal, not an error.

## 3. STOPs it touches

- **L257** (`long-visit-residual--visit-kernel-ceiling`, stops-c.md:588; binding SHARE + FT). S2's entry and length
  terms (at most 1.87 ms x1) are earlier resolution of exactly the mispredicts L257 priced. They lie inside its closed
  control-flow ceiling. L257 gives 6.3-7.1 ms x1 for the ordering term at the 1T clock (8.5-8.8 ns a visit at
  5.3 GHz). Adding the length mispredicts and converting at 4.881 GHz gives **8.96 ms x1** (`spell_s2_check_price.py`).
  - S2 speeds visits. L257's rescue says to change per-page work or remove visits instead.
  - S2 does not remove SHARE. Even every LONG mispredict made free stays below the bar.
- **L108** (packed-word16, stops-b.md:736; NO-HEADROOM). Adjacent but not repeated. The lens/widths load is
  cache-resident, and S2 keeps a parallel u16 adv load, so it removes no load bandwidth. It claims only that the load
  leaves the branch's dependence chain, which L108 did not test. The PMU agrees with L108's binding. The short loop
  retires 0.808 of 4-wide slots, with 0.4% of slots front-end bound and 0.0525 L1-miss loads a code, so the load
  costs issue slots, not bandwidth.
- **Lessons from stops-c.md:**
  - Lesson 9 applies: register pressure in the 12-lane chase (section 4).
  - Lesson 10 applies: layout fragility. The shipped loop avoids the JCC-32B erratum; jcc32 runs 2.954 cycles a code
    against 2.977 default. A new loop layout is UNKNOWN.
  - L226 is not repeated: S2 keeps the branches, so there is no CHAIN + MEM on the dst chain.
- **dead-ends.tsv:20** (code-order conjugation, null): the closest earlier relabelling of the code alphabet. Its
  purpose was layout, not addressing, so it is not the same mechanism.

## 4. Charges: my price (`spell_s2_check_price.py`, x1, ms x1)

| item | ceiling | realistic | pessimistic | class |
|---|---:|---:|---:|---|
| shl removed, 1 fused uop per short code (24.86 M; 0.309 cycles at the measured issue rate / 0.25 / 0.15) | +1.58 | +1.27 | +0.76 | PRICED |
| entry branch resolves one indexed L1 load (5 cycles) earlier: 0.825 mispredicts x 5 / 4 / 2 cycles x 1.708 M | +1.44 | +1.15 | +0.58 | UNKNOWN (bound PRICED) |
| **LONG path: long_word decode removed, uncredited by the inventor.** 11 instructions / 9 fused uops: `mov`, `shl`, end load, `cmp [rsp+0x68]`, `setb`, `cmp/jb`, `test/jne`, `sub`, `add r10,[rsp+0x60]`. Priced at the floor's 0.391 cycles a uop / 4-wide less an adv-sentinel check / 5 effective uops | +1.23 | +0.70 | +0.43 | PRICED (asm) |
| **length-class branches, uncredited by the inventor:** adv is already loaded when the entry branch recovers. 0.206 mispredicts x 6 / 4 / 1 cycles | +0.43 | +0.29 | +0.07 | UNKNOWN (bound PRICED) |
| chase pi load on every lane-step, idle lanes included (1.39 lane-steps a hop): 0 / 0.075 / 0.25 cycles a lane-step | 0 | -0.57 | -1.89 | UNKNOWN |
| capture: pi with the stop entry, u16 adv, LONG descriptors at negative i, slot copy or in-place 2c numbering, validation (7 uops at 4-wide / 12 at IPC 3.5 / plus a 25% class mispredict at 3.65 ns) | -0.15 | -0.30 | -0.57 | PRICED |
| L1 pressure: u16 adv instead of u8 widths (+1.8 KB a block on a hot set of about 31 KB that already misses L1 on 0.0525 loads a code) | 0 | -0.05 | -0.27 | UNKNOWN |
| fallback for the i16 tape | 0 | 0 | 0 | PROVED (exhaustive over the 233 blocks' code counts) |
| **net** | **4.53** | **2.49** | **-0.88** | |

Held-out, at the same output size:
- Map regime (m/n 0.2247, LONG 61.49% of bytes; 47.1 M codes, 2.42 M LONG, c00/c07 prices): ceiling 7.11, realistic 3.72, pessimistic -1.87.
- 8 dev captures' mix: ceiling 6.75, realistic 3.44, pessimistic -2.16.

Wall equivalent at x1 realistic: 0.80-0.96 ms on the 135.9 ms call.

Charges the inventor missed or misplaced:
1. **Chase register pressure.** The inner loop of `run_out_u16_const_bits::<17,12>` (0x53ed0..0x540d3, 101
   instructions, 12 links loads) uses **16 of 16 GPRs** (`spell_s2_check_asm.py`). A per-hop pi load has no free base
   register. It needs one of two things:
   - a stack-resident table (`[rsp+rbp*2+OFF]`). The touched entries are at most 3,892, about 8 KB, but the stop entry
     lies at index 32,767 or 16,383;
   - a spilled lane. L275 measured lane state in memory, with a prefetch a hop, at 0.4-0.7 ns a hop on the VM.
     Dropping to 11 lanes would cost about 9% of the chase, roughly 2.6 ms (my estimate from the 12/11 lane ratio on a
     latency-bound chase, not a measurement).

   The inventor's 0.544 ms assumes a free load.
2. **Idle lane-steps.** The chase runs its body on 26.8-28.7% idle lane-steps (L271, chase-lane-drain), so pi is
   loaded 1.39 times a hop, not once.
3. Class-branch mispredicts in construction (pessimistic case only).
4. The u16 adv range and its sentinel.
5. The L1 footprint.
6. The B5 obligation for negative indexing.

Charged at zero, with a reason: CRC, RLE1 and first touch (identical write pattern); tape footprint (u16 to i16);
allocation (per-worker reusable scratch of at most 20 KB).

**Mechanism bound** (every gain at its bound, every cost zero): **4.68 ms x1**. Making every LONG entry and length
mispredict free, which is not this mechanism, gives 8.96 ms x1. Both are below 10.58. To reach the bar, S2 would have to
remove about 21 of the 24.8 cycles of each mispredict by earlier resolution alone. That is impossible, because the
recovery (6.0 cycles) and the front-end refill remain.

## 5. Novelty and duplicates

- **Recombination: true.** S2 is a representation change in name: a bijective relabelling of the code alphabet plus a
  x2 pre-scale. It is shared by two known stages, chase output and spelling input, and every operation is unchanged:
  the same stores, exits and copies. That is a re-parameterisation of known stages.
- The fact the inventor names is real and verified in the binary:
  - the shipped LONG test waits on two dependent loads, `movzx r11d,[rdx]` then `movzx eax,[rbp+r11]`, before
    `cmp rax,0xff; jne` at 0x32403-0x3240f;
  - the slot index costs `shl r11d,4` at 0x323e0.

  Closest earlier relabellings: dead-ends.tsv:20 (code-order conjugation) and L108 (dictionary representation).
- **duplicate_of: none** in the pool. c6 and c9-c16 are other mechanisms. S2 is a subset of the inventor's own S1
  (class-split page spelling), which is not in the pool.

## 6. Judgement

- **Plausibility** that a body of this shape saves at least 10.58 ms x1 on both x1 and held-out: **0.003**. The
  mechanism bound is 4.68 on x1. Only unattributable layout luck is left.
- **Uncertainty:** 0.1 on the verdict. The realistic magnitude is wide, -0.9 to +4.5 ms x1, and is dominated by
  two UNKNOWNs: how much of the 5 cycles of earlier resolution is realised, and the chase pi slack under 16-GPR
  pressure.
- **Refine hint (single most valuable):** apply pi where codes are packed, not per hop.
  - The packing sites are `pack = b.code() << bits` per band in flatq.rs:260 and :353 (827,858 bands), plus the RLE1
    edit at interval_rle.rs:696. This is the narrow route; the `wide` route keeps codes in `extra` (flatq.rs:261) and
    is untouched. Put the LONG class in the top bit of the code field, `1 << (31-bits)`, with
    inline values 2i. This fits: the maximum ni / 2^(30-bits) is 0.734 and nl 0.216 (block 268: 3,006 inline and
    885 LONG against 4,096). The stop value 2^(32-bits) - 1 is odd, so it cannot collide.
  - The 16-GPR chase is then untouched. The largest UNKNOWN cost (-0.57 / -1.89) becomes a per-band table load of
    about 0.2-0.3 ms.
  - The LONG test becomes `test r11d, mask; jnz`, which macro-fuses.
  - Do not refine S2 alone. Carry it only as a composable sub-lever of a spelling body that earns native time.
- **Next action:** the cheapest step that would raise or kill S2 is one extra copied-kernel stream in the existing i9
  long-visit PMU harness (`research/explorations/long-visit-residual/pmu-i9`), measured when a composed spelling body
  is already being built there. The stream is the S2 short loop: `test/js` entry, scale-8 slot and u16 adv, with adv
  held in a register on the LONG path.
  - Kill if short codes save less than 0.15 cycles a code, or a LONG visit saves less than 2 cycles.
  - Otherwise it adds at most about 4.5 ms x1 to that composition.
  - It does not earn native execution alone.
