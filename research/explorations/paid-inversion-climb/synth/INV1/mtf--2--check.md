# Check: cell-mtf candidate 2, `mtf-lane-swap-move` (independent, adversarial)

Status: **COMPLETE.** Verdict **marginal**: exact, kept for composition, not refined. Its charged ceiling is
**3.81 ms x1** and its realistic saving about **2.5 ms x1** (range 0.6-3.8). Both are below the 10.58 ms bar.

Checker of candidate C2 in [mtf.md](mtf.md) (inventor INV1, cell `mtf`). The work was build-free: Python 3
with numpy on the 16 captures, plus llvm-mca 18 as a static screen on hand-written assembly. Nothing was
compiled.

Inputs read:

- the inventor's file and its witness scripts, read to know the claim (my numbers come from my own script);
- `vocab/prices.md`, including its corrections;
- `map/stops-a.md` (L31, L58, L62, L73), `map/stops-b.md` (section 2), `map/stops-c.md` (L196, L199-L203) and
  `map/live.md` (#3940);
- `map/code.md` section 5.2;
- the shipped `src/runs.rs` at pin 10ffe9de12b6 (`steps()` :485-531, `second()` :541-578, `front_avx2_u8`
  :1121-1371, move :1303-1321);
- `src/runs/ranks.rs` at #3940's head 3e28f5db (move :376-390);
- `research/cost-map/results/i9-stage-counters.json`;
- `hot-loop-chain-mtf-front/results/mca/*.s`;
- the prior arms `examples/runs_front_fill_dissection.rs` (`YMM_STEPS`), and
  `docs/journal/2026-11-27-explore/runs-front-and-fill-dissection.md` with `frontier/deltas/2026-11-28-runs-front-and-fill-build-stop.md`.

## Result

| item | inventor | this check | class |
|---|---|---|---|
| exactness | PROVED, ranks 0..31 on the identity list | **PROVED**, and more widely: see the list below | PROVED |
| far moves a literal, x1 / dev | 0.0142 / 0.0165 | 0.01419 / 0.01653 | count |
| move slots, shipped -> body | 14 -> 9 (5 saved) | 14 -> 9 (5 saved) on near moves only, 98.58% of literals | PRICED |
| slot price | 0.771 ms x1 | 0.7706 (= 0.25 x 32.537 / 10.556) | PRICED |
| far path | +2 slots an event, +0.02 ms | **-1 uop an event (-0.011 ms)**: `below0` is X itself | PRICED |
| ceiling | 3.85 | **3.81** (width price); 3.64 at the oracle price; 3.37 at the oracle net of far-move mispredicts | PRICED |
| if the i9 does not un-laminate | not stated | 0.76 | PRICED |
| llvm-mca 10.23 against 8.62 cycles | cause UNKNOWN; lowers plausibility | **reproduced, and the cause is a model artefact.** Split-load forms reverse the sign: 8.11 -> 7.12 cycles at 4-wide | screen |
| realistic | 1.5 (0-3.7) | **2.5** (0.6-3.8) | PRICED, with the conversion UNKNOWN |

My exactness checks:

- ranks 0..31 as sentinel-tagged selection networks, with no OR collision;
- 20,000 random byte lists;
- the YMM far path, for t = 0..222;
- 16 of 16 captures end to end (L, records, counts);
- 40 synthetic blocks with 255 bytes in use.

## 1. The body as checked

X = [f0 | f1] is held in one YMM register. A near move (s < 33, r = s - 1) is computed as:

- Y = `vperm2i128(X, X, 0x01)`, which is [f1 | f0];
- X' = `vpshufb(X, [a|c]) | vpshufb(Y, [b|d])`.

The row r is the shipped `Step` regrouped as [a|c] at +0 and [b|d] at +32. That is 64 B a rank and 2 KiB in
all, the same as `STEPS`. It is addressed through one register (`shl`, `add`, then `[r8-0x40]` and
`[r8-0x20]`), so there is no indexed load-op. The byte is c = `vmovd(xmm X) & 0xFF`, as shipped.

The regrouping is exactly the `YmmStep { same: [a|c], cross: [b|d] }` table of the 2026-11-27 dissection and
#1238 attempt 1 (`d5e95794`), and the addressing is V1f's (L199).

**Far path (my form).** `second()` reads only `below.hi` (its `permute2x128::<0x03>` takes the high lane of
`below`), so `below0` = X needs no `vinserti128`. The epilogue is:

1. `vperm2i128(X, X, 0x08)`, which gives [0 | f0];
2. `vpalignr(X, that, 15)`, which gives [0, f0[0..14] | f0[15], f1[0..14]];
3. `vmovd` of v, then `vpor`.

That is 4 uops against the shipped 4 plus 1 (`vinserti128`), so -1 uop per far move.

The d5e95794 arm extracted and reinserted both halves around `second_shipped`. This form does not need to.

## 2. Exactness (PROVED)

`mtf_lane_swap_check.py` part A:

- **Rows.** The pinned `steps()` is transcribed line for line, and a source guard finds its branches in
  `runs.rs` (True).
- **AVX2 byte model.**
  - `vpshufb` per 128-bit lane, using the low 4 bits and zeroing on bit 7.
  - `vperm2i128`, with both selector fields and the zero bits.
  - `vpalignr` in `_mm256_alignr_epi8` operand order.
  - `vpor` on sentinels, with a collision assertion. A position that both sides fill would raise.
- **Near move.** Every rank 0..31 is run on position tags, against the list move.
  - Lane-swap body: True. Shipped 4-shuffle body: True.
  - Each body is therefore a fixed selection network per rank, independent of content.
  - 20,000 random 32-byte lists (values 0..255, so 0x00 and bytes of 0x80 or more included): True.
  - Both 32-byte row halves lie in one 64-byte line once the table is 64-byte aligned, so there are no split loads.
- **Far move.** For every t in 0..222, on three random 256-byte permutations, the YMM form equals the shipped
  form equals the list move. This covers both the 32-byte head and the 224-byte tail (True).

Part B runs end to end on the captures. Every one of the 16 blocks is decoded by a YMM-model front:

- the first 4,000 near moves of each block are simulated instruction by instruction, and the rest by the
  network that simulation defines;
- every far move is simulated in full;
- the results are compared with B.L and with a plain-list reference: the byte sequence, the records cut at
  CAP = 127 (including the opening run on `s2u[0]`), and the counts.

Result: **16 of 16 exact.** 40 synthetic blocks of 6,000 literals with 255 bytes in use, and ranks 15, 16, 31,
32, 33 and 254 forced, are also exact.

The body changes no branch, refusal, record, count or bitmap. So there is no interaction with RLE1, CRC,
LIMIT, the primary row or the block edges: none of them reads the head's representation. No counterexample
exists to find.

## 3. Counts and price, reproduced and corrected

**PMU.** I recomputed the i9 counters (`mtf_rle2`, default, 10t_direct, v0.5.33, divided by 4 x 15,147,621
literals). Per literal:

- 10.556 cycles;
- 28.28 instructions;
- 31.62 retired slots;
- 0.0717 mispredicts;
- TMA: retiring 74.9%, bad speculation 11.0%, back end 11.1%, front end 3.0%.

So 3.082 ms x1 is one cycle a literal, and **0.7706 ms x1 is one fused slot** at the 4-wide bound. Both
reproduce.

**Un-lamination premise.** Four of the 5 saved slots rest on this premise, so I re-argued it.

- The PMU's slots exceed its instructions by **3.34 a literal**.
- The hot path is 26 instructions. `hotpath.py` drops the `jne` that fuses with `test`. Three
  compare-and-branch pairs fuse.
- With the 4 indexed `vpshufb` un-laminated, the hot path is 29 slots. The rest of the stage (Pass 1,
  `second()`, seeks, long runs) is then 2.62 slots for 2.28 instructions, a ratio of 1.15, which is plausible.
- Without un-lamination it would need 5.6 to 7.6 slots for those 2.28 instructions, a ratio of 2.5 to 3.3,
  which is implausible.
- Intel and Agner document the behaviour for the Skylake family: 3-operand VEX load-ops with an indexed
  address un-laminate.

So this is PRICED from documentation plus PMU consistency. It is not measured as a delta on the i9. I put it
at about 0.9.

**Slot ledger, a near literal (fused domain, Skylake rules).**

| body | move slots | saved |
|---|--:|--:|
| shipped | 14: `cmp`/`jae` 1, `shl` 1, 4 indexed `vpshufb` 8, 2 `vpor` 2, `vmovd` 1, `movzx` 1 | - |
| shipped, if the i9 does not un-laminate | 10 | - |
| lane swap (candidate) | 9: `cmp`/`jae` 1, `shl` 1, `add` 1, `vperm2i128` 1, 2 `vpshufb` 2, `vpor` 1, `vmovd` 1, `movzx` 1 | **5** (1 without un-lamination) |
| lane swap with indexed rows (d5e95794) | 10 | 4 (2 without un-lamination) |
| V1f (XMM pair, one-register rows) | 11 | 3 |

**Ceiling.**

| price basis | ms x1 |
|---|--:|
| inventor: 5 slots on every literal | 3.85 |
| near moves only (5 slots x 0.98581) plus -1 uop a far move | **3.81** |
| move-free oracle price, 0.739 ms a slot | 3.64 |
| oracle price net of the far-move mispredicts that oracle also removed (0.78 ms), 0.683 ms a slot | 3.37 |
| no un-lamination on the i9 | 0.76 |

**Shares.** The saving is 11.7% of the mtf stage on x1 and 11.6% held out, with the same per-literal slots
(far moves 0.01653).

- The held-out stage table does not exist, so the held-out share of the whole call is UNKNOWN.
- Dev has 1.413x the literals a row, so the share is larger there, not smaller.

**Charges the inventor did not list.** All are small. None is likely large.

| charge | ms x1 | class |
|---|--:|---|
| bookkeeping (state: X, the 224-byte tail as shipped, a static table); block setup saves 1 load, far moves save 1 uop each | -0.011 | PRICED |
| mispredicts: no branch added or removed | 0 | PRICED |
| memory: the same 64 B of L1-resident rows a near literal; 2 loads instead of 4 | 0 | PRICED |
| allocation, first touch, RLE1, CRC, fallback, downstream (`Runs` identical) | 0 | PRICED |
| table: a second 2 KiB rodata table if `fold.rs` keeps `STEPS`; never hot at the same time | 0 | PRICED |
| code layout and JCC erratum in the default build | about +-0.5 | UNKNOWN, bounded by the shipped default-against-jcc32 gap of 0.167 cycles a literal = 0.51 ms |
| **recurrence**: the list chain goes from 2 to 5 cycles (`vperm2i128` 3, `vpshufb` 1, `vpor` 1) | 0 here | PRICED |

The recurrence does not bind at about 9.3 cycles a literal after the change. No mispredicting branch
(`s >= 33`, `w == 0`, total > 127) depends on X, so flush recovery is unchanged. It does set a stage floor of
5 x 3.082 = **15.4 ms x1**, against 6.2 for the shipped chain. Any composition that cuts this stage further
meets that floor. C1's floor body (21.23 slots including the held output, so 5.31 cycles) clears it by only
0.31 cycles.

**Composition partner.** The walk trim is at most 2 slots (1.54 ms), not 3 (2.31):

- the "test" slot in hot-A.s stands for the fused `test`/`jne`;
- branching on `blsr`'s flags still costs one unfused branch slot;
- only the `jmp` (by rotation) and the `mov` (by unrolling) go.

The in-cell best composition is therefore at most about **5.35 ms**, not 6.2.

**#3940 (3e28f5db).** `ranks.rs` at :376-390 uses the identical `STEPS` move and `super::second`. The slot
saving is therefore identical, and the body is not a second producer of Pass 1, records or `ret_start`.

- That loop also writes Pass 1's outputs, so it is larger a literal. Its slot price there is UNKNOWN (no PMU),
  and is taken as equal if it is still issue-bound.
- A native build edits the same function as the held composition. It has to be stacked on #3940 or
  coordinated with its holder.

## 4. The llvm-mca screen: reproduced, and its cause

`llvm-mca -mcpu=skylake -iterations=200` gives 8.62 cycles/iter for hot-A and 10.23 for the inventor's
`mtf_hot_lane_swap.s`. The 1-cycle stand-in (`vpshufd ymm3,ymm2,0x4e` for `vperm2i128`) also gives 10.23.
All of this reproduces.

The timeline shows the cause (iterations 30-31, start and done cycles).

| body | step | start | done |
|---|---|--:|--:|
| hot-A | `vpor xmm2`, iteration 30 | | 276 |
| | `vpshufb xmm7,xmm2,[rdx+r9-64]`, iteration 31 (its address was ready about 40 cycles earlier) | 275 | 282 |
| | `vpor`, iteration 31 | | 284 |
| lane swap | `vpor`, iteration 30 | | 323 |
| | `vperm2i128`, iteration 31 | 323 | |
| | `vpshufb ymm8,ymm3,[r8-32]`, iteration 31 | 324 | 332 |
| | `vpor`, iteration 31 | | 333 |

So the period is 8 cycles for hot-A and 10 cycles for the lane swap.

llvm-mca issues a folded load-op only after the producer of its register operand has issued, and then charges
its whole load latency (7 cycles XMM, 8 YMM). The load latency therefore lands on the loop-carried list chain.

- hot-A: 7 + 1 = 8, hence 8.62.
- Lane swap: 1 + 8 + 1 = 10, hence 10.23. The stand-in changes nothing because the binding link is the YMM
  load-op, not the lane swap.
- An isolated chain `vpshufb xmm2,xmm2,[rdi]` runs at 1.09 cycles/iter in the same tool, so the read-advance
  works only when the producer has already issued.
- On the hardware the load half of a micro-fused uop dispatches as soon as its address is ready (Agner). The
  real chains are therefore 2 and 5 cycles.

The model also has 6-wide dispatch, a 60-entry scheduler and no un-lamination, against the i9's 4-wide fused
rename and 97-entry RS.

With every folded `vpshufb` rewritten as a load plus a register shuffle, which is hardware-like decoupling:

| variant | uops | SKL 6-wide | SKL 4-wide | ADL |
|---|--:|--:|--:|--:|
| A (shipped) | 31 | 8.62 | 8.79 | 9.12 |
| LS (candidate) | 28 | 10.23 | 10.28 | 10.13 |
| LS, `vperm2i128` -> 1-cycle stand-in | 28 | 10.23 | 10.28 | 10.13 |
| LS, indexed rows (d5e95794) | 27 | 10.10 | 10.13 | 10.12 |
| A, split loads | 31 | 6.07 | **8.11** | 5.68 |
| V1f, split loads | 31 | 6.17 | 8.11 | 5.66 |
| LS, split loads | 28 | 5.54 | **7.12** | 5.18 |
| LS, split loads, 1-cycle stand-in | 28 | 5.47 | 7.12 | 5.16 |

At 4-wide both split forms run at the dispatch bound, with no scheduler-full stalls and no dependency
bottleneck. They are 3.82 and 3.93 uops a cycle. The lane swap is **0.99 cycles/iter faster**, which is 3.01 ms
x1 at 3.082 ms x 0.9858.

That is a pessimistic reading for the lane swap. The model counts its micro-fused load-ops as 2 uops each,
whereas on the i9 they are 1 slot. The fused-domain model gives 1.25 cycles.

The screen therefore agrees in sign and roughly in size with the slot model. It is a screen, not a timing.

The Intel-VM figures (-3.9..-4.5%) are attempt 1 against the master of the day, not an A/B against the shipped
XMM move. Attempt 2 (791ee415) on the same VM gave -2.86..-5.04%. The only direct Intel A/B is the dissection's
C1_t32p against C3_xmm, -10.6..-12.2% of the front. That was against an XMM arm of an earlier round whose form
the final example no longer contains, and on a 2.30 GHz Xeon VM of unrecorded core type. Both are indirect.
Neither contradicts the result above.

## 5. STOPs repeated (map/stops-*.md)

- **L62 (#1238 attempt 1, d5e95794 `YMM_STEPS`): same mechanism.**
  - L62's binding costs were cross-vendor shuffle latency (Zen 3 regressed through the same 2 -> 5 cycle
    chain), then a small share against CI noise.
  - The candidate removes neither. On the i9 the chain does not bind (PRICED, section 3). The Zen 3
    regression would still need an Intel-only dispatch in production, which costs no CPU on the target.
  - The "small share" remains: 3.81 against 10.58.
  - The i9 rescue verdict (`frontier/deltas/2026-11-28-runs-front-i9-rescue-verdict.md:23`) left exactly
    this arm as an untested Intel rescue. That is consistent with marginal, not with a closed STOP.
- **L199 (V1f one-register rows).** Its binding cost, the extra ALU uop, is still paid. On the i9 it is offset
  only through the un-lamination premise, which is documentary and PMU-consistent but unmeasured, as L199's
  rescue states.
- **L196 (move SHARE).** The whole move is worth about 10.35 ms x1 even when it is free. Any move-only body
  therefore stays below the bar, and this one is about a third of that. This is the binding reason it is
  composition-only.
- **L58 and L73, the alternative heads.** The 1-shuffle s < 17 head and LUT16 lost to mispredicts. They are
  not repeated: the body is branch-free on near moves.
- **L201 (V3/V3b).** The 3-shuffle XMM move costs 13 slots on Skylake. The lane swap dominates it at 9.

## 6. Novelty and duplicates

- **Recombination: yes.** The body is `YMM_STEPS` (the dissection's `U1_u32`, then d5e95794) re-addressed in
  V1f's form, with `vperm2i128` in place of the equivalent `vpermq $0x4e`.
- New here:
  - the i9 slot pricing;
  - the exhaustive check of the regrouped rows and of a YMM far path with `below0` = X (not in d5e95794);
  - the resolution of the llvm-mca artefact.
- **duplicate_of: none.** Pool c1 is the inventor's STOP bound for `Syms -> Runs`. It uses this body as its
  move floor, but it is not the same mechanism.

## 7. Verdict

**Marginal** (kept for composition, not refined). It is not refuted:

- it is PROVED exact;
- every number reproduces;
- no binding cost is unpriced and likely large.

**Ceiling** 3.81 ms x1. It replaces the near-move portion of the mtf stage in `runs::front_avx2_u8` on master,
and the same move in `ranks.rs` on 3e28f5db.

**Realistic** 2.5 ms x1. This is about 0.9 that un-lamination holds, times an issue-to-cycle conversion of
0.75-1.0 on 3.81, with the 0.76 no-un-lamination case on the other 0.1. The 3.01 ms of the de-artefacted
4-wide screen sits inside that range.

**Plausibility 0.0** that a body of this shape saves the bar on x1 and held out. Its charged ceiling is 36% of
the bar, and L196 caps any move-only body near 10.35 ms even when it is free. **Uncertainty 0.5**, which is on
the realistic figure only.

**Next action**, the cheapest step that raises or kills it, run through the principal: do not run it alone. When
a composition that contains it is staged, read back the i9 PMU on `mtf_rle2` for the d5e95794 rows addressed in
V1f form against master. Kill it if retired slots fall by less than 3 a literal or cycles by less than 0.5;
otherwise credit it at the measured value. Until then, carry it in compositions at 2.5 [0.6, 3.8] ms x1, with
the 15.4 ms stage floor its recurrence imposes.

## Witness

```sh
cd /home/user/mibz2/research/explorations/paid-inversion-climb/synth/C/scripts
python3 mtf_lane_swap_check.py              # about 11 s; llvm-mca 18.1 on PATH (--no-mca skips part D;
                                            # --json FILE writes every number)
```

- **Inputs.**
  - The captures: `/home/user/scratch/pic/captures`, 16 blocks per `captures/MANIFEST.json`, decoder pin
    10ffe9de12b6.
  - `/home/user/scratch/pic/base/src/runs.rs` at pin 10ffe9de12b6.
  - `research/cost-map/results/i9-stage-counters.json` (PR #3718, v0.5.33).
  - `hot-loop-chain-mtf-front/results/mca/hot-A.s` and `hot-V1f.s`.
  - `synth/C/scripts/mtf_hot_lane_swap.s`, unchanged. The variants are generated in a temporary directory by
    `split_loads()` and string substitutions in the script.
- **Key output.**
  - Transcription guard True. Near ranks 0..31 True for both lane swap and shipped. Random lists True. Far
    t 0..222 True.
  - 16 of 16 captures exact. Far moves 0.01419 (x1) and 0.01653 (dev). Synthetic 40 blocks exact.
  - 0.7706 ms a slot. Ceiling 3.85 (inventor) and 3.81 (near only). Oracle 3.64 (3.37 net). No un-lamination
    0.76.
  - The llvm-mca table and the iteration 30-31 chain timings above.
