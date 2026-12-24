# INV1 cell: spelling (Tour -> Output, 117.25 ms x1; 55.97 after floors)

Inventor worker of `explore--paid-inversion-climb`, cell **spelling**. Build-free: Python 3 + numpy on the shared
captures only. Pins: decoder `10ffe9de12b6` (`/home/user/scratch/pic/base/src`), captures per
`../../captures/MANIFEST.json`, i9 PMU readback `research/explorations/long-visit-residual/pmu-i9/readback/extras.txt`
(run-20261223T001034Z, 0.5.35 default build). Status: **complete** (two candidates; S1 needs a native replay).

Scripts (all under `synth/C/scripts/`, outputs in `synth/C/scripts/out/`): `spell_csp_census.py`,
`spell_csp_replay.py`, `spell_csp_price.py`, `spell_csp_possible.py`.

## 0. Prior records read for this cell

STOPs and kills that bind this cell (map/stops-a, stops-b, stops-c; binding cost in brackets):

| row | what | binding |
|---|---|---|
| L35 | literal fast paths +20..+39% | MISP (literal branches) |
| L108 | PackedWord16: length in slot byte 15 | NO-HEADROOM (the lens load is nearly free) |
| L184 | deferred-tour writer rewrites (A, B, C, D, R) | lookups, JCC alignment, tile flush, NT on demand-zero pages |
| L195 | inline LONG copy in `Program::spell` | SHARE + MISP |
| L210-L213 | GPR u128 low, pshufb low, T2 4x unroll, SSE2 2x | SPILL; MISP + CHAIN; T2: 4x unroll doubled the LONG hit rate a iteration (23% vs 10.9%) |
| **L226** | **PB2-PB4 / TB2-TB4: two-pass page-batched branchless dispatch, 1.29-2.03x slower** | **CHAIN + MEM: 3-cycle XMM->GPR movq of the length and per-code (dst_p, raw) stack stores on the serial dst chain for all 93.57% short codes** |
| L244, **L257** | LONG visit control-flow ceiling (i9 PMU) | SHARE + FT: control flow <= 6.3-7.1 ms x1; rescue "change what the kernel does per page, not per visit, or remove the visits" |
| **L245** | uniform 64 B one-pass dispatch, equal warm | XFER (FT); it copies 64 B (two YMM stores) for every code |
| L249 | literal-pair patch: 19.8% fewer codes buy 4.9% of spelling | classification + patch cost against 0.382 ns a row |
| C2 (theory-data) | SIMD all-literal 16-code windows | 5.6 ms measured ceiling (2.7 after streak-entry misses) |
| spell-xmm8 | branch-free 8-wide literal compaction | measured +3.20% D / +3.47% J whole call (`frontier/deltas/2026-12-21-factorial-stack-batch0-diagnosis.md:22`) |
| output family | NT stores, prefault, huge pages, uffd, placement; climb b E1 `RetiredOutput` (CLFLUSHOPT) | FT / not this cell |

Live holds (`map/live.md`): nothing holds spell, the chase or the dictionary. The unheld card
`hot-loop-chain-spelling-production` owns `src/open/out_tail_tour.rs` and `src/open/out_tail_tour/program.rs`; both
candidates edit them and a handoff must say so. Neither candidate draws on Pass 1, the run records or `ret_start`, so
the #3940 hold is untouched and the prices are the same on master and on #3940 head 3e28f5db (spelling, the chase
and the dictionary are downstream and unchanged by it).

Corrections recorded here:
- L257's "all visit work on x4 ... (about 14.5-14.8 ms x1)" counts the 6,832,204 x4 **LONG** visits only. The whole
  in-loop spelling work is 3,001 warm user cycles a 4 KiB output page (extras.txt) x 51,196 pages = 153.6 M cycles x1
  = **31.5 ms x1** at 4.881 GHz; it splits as 24,859,789 short codes x 2.98 = 74.1 M cycles plus 1,707,792 LONG
  visits x 46.8 = 79.9 M cycles (sum 154.0 M).
- The PMU short-code and visit prices exclude CRC: the counted runs call `lv_emit(.., with_crc = false)`
  (`research/explorations/long-visit-residual/setup_worktree.py:64-85`, `pmu-i9/lv_pmu.rs:264-313`).
- The bar in cycles is 10.58 ms x 4.881 GHz = 51.6 M cycles x1, which is **33.5% of the in-loop work**. First touch
  (41.34), CRC (12.75), RLE1 (3.63) and the in-situ memory excess are outside every kernel body of this cell.

Evidence searches with no record found: `backfill`, `hole` + LONG, `true advance`, `advance table`,
`class-ordered`, `sign` + tape, `deferred LONG fill`, `placeholder`, `prefetchw` (docs/journal, frontier/deltas,
research/explorations).

## 1. Reference: what the shipped spelling does and costs

Path (decode_parallel, direct route): `Program::emit` (`out_tail_tour/program.rs:139-176`) walks segments in final
order and pages along `next_page`; each 256-code page goes through `spell_program_page` (`out_tail_tour.rs:818-875`)
-> `spell_codes_fast` -> `spell_inline_long_avx2` -> `spell_inline_long_body::<true>` (`:465-521`). Per code: u16
tape load, `widths[w]` load, test `len != LONG`, 16 B slot copy, advance. Per LONG: `long_word` decode with slice
bounds, two bound tests (`end > end_max || end + (cnt - wi - 1) * 16 > limit`), `copy_long_avx2_bl64` (`:380-420`:
16..64 B four overlapping 16 B pieces; > 64 B a 64 B loop and an overlapping tail). The tile CRC follows every 32 KiB.

Measured (i9 PMU readback, 1 thread, warm, 5.3 GHz, CRC excluded):

| | x1 (233 blocks) | c00 / c07 held-out |
|---|---:|---:|
| short code | 2.98 cycles, 11.55 instr | 3.02 / 3.01 |
| LONG visit | 46.8 cycles = floor 19.4 (57.6 instr, IPC 2.96) + ordering 20.5 (0.825 mispredicts x 24.8) + bytes 6.9 | 45.7 / 46.3 (bytes 2.9) |
| mispredicts a LONG visit (real - short) | 1.10 | 1.12 / 1.14 |

The short code is about nine fused uops (`movzx` code, `movzx` width, `cmp/je` LONG, `shl` for the x16 slot
index, slot load, store, `add dst`, `add p`, `cmp/jb`) plus 0.55 instructions a code of per-page call overhead, so it
issues about 3.19 fused uops a cycle. The LONG test sits on every code, which is why the record's unrolls (T2, the
2x pair test) lost: a LONG anywhere in an unrolled group exits it.

Census on the captures (`spell_csp_census.py`; pages modelled as 256 codes inside the 96 retained-rank segments,
0.998 of production's `num_pages` on the x1 blocks):

| | x1 captures (8) | held-out captures (8) |
|---|---:|---:|
| codes: literal / short 2-16 B / LONG > 16 B | 82.65% / 11.56% / 5.79% | 76.85% / 18.72% / 4.43% |
| LONG share of bytes; mean LONG | 77.45%; 85.8 B (full x1: 99.8 B) | 59.60%; 57.7 B |
| LONG 17-32 / 33-64 / 65-128 / 129-256 / > 256 | 31.3 / 30.6 / 19.0 / 12.4 / 6.7% | 36.8 / 47.2 / 9.1 / 4.3 / 2.5% |
| LONG a page; pages with none | 13.60; 2.8% | 10.71; 12.3% |
| 64 B loop steps a LONG; longest word | 0.836; 1,607 B | 0.341; 1,066 B |
| adjacent LONG pairs a LONG; class changes a LONG | 0.256; 1.49 | 0.224; 1.55 |
| code space used (256 + short + LONG bands) / 2^(31 - bits) | max 0.441 (block-costs, 233 blocks) | - |

Full x1: m 26,567,581 codes, 1,707,792 LONG (6.43%), 24,859,789 short, 115,382 pages.

## 2. Candidates

### S1 `class-split-page-spelling` (CSP): uniform slot pass with true advances, then an exact LONG fill

**Signature.** `ClassTape + ClassDict -> Output`, root_sig `Tour -> Output` (`T.possible(["Tour"], ["Output"])` =
True, budget 117.25). New types (registered in `synth/types.md`): `ClassTape` (the page tape with each code
replaced by `pi(c)`, a signed, pre-scaled class code), `ClassDict` (slot', adv, src tables indexed by `pi(c)`) and
the transient `Ckpt`. `spell_csp_possible.py`: `possible(["ClassTape"], ["Output"])` = True and
`possible(["Tour"], ["ClassTape"])` = True (value-equivalent); the lossy controls `ClassBits -> Output` and
`AdvOnly -> Output` are False. The exhaustive suite's words are at most 8 B, so it has no LONG word; LONG exactness
rests on the replay below.

**Replaces** the in-loop part of spell+check: `spell_program_page` / `spell_codes_fast` /
`spell_inline_long_body` / `copy_long_avx2_bl64` inside `Program::emit`. It **adds** one L1 load a visit to the
chase (`run_out_u16_const_bits`, the batch store) and table construction at `Program::capture`. First touch, CRC,
RLE1 (`edited_length` already edits the dictionary before the tour) and Track T are unchanged.

**Mechanism.**
1. *Representation (capture, after RLE1's edits, before `record`).* Number the dictionary by class: inline codes
   (literals 0..255 and short words) keep `i >= 0`; LONG codes get `i = -1, -2, ...`; the tape value is `pi(c) = 2i`
   as i16 (even; the segment-stop sentinel maps to an odd value). Build `slot'[i]` (16 B: the inline word, or a LONG
   word's first 16 bytes), `adv[i]` (u16 true length, 0 for count-only codes) and `src[i]` (u32 start of a LONG word
   in `long`), each as one contiguous array with its base at index 0, so negative indices reach the LONG entries;
   validate every LONG `src + adv` against `long.len()` once here; `max_adv` = the largest advance. Fallback to the
   shipped path when a word exceeds 65,535 B or a class exceeds 16,383 codes (none on the captures).
2. *Chase.* `batch[lane][step] = pi[(x >> BITS)]` instead of `(x >> BITS) as u16` (one L1 load a hop, off the chain;
   Track T instantiates the identity variant at no cost).
3. *Pass 1 (every code, no test).* Eight codes an iteration: `movsx` code, `movzx adv[base + 2i]`, slot load
   `[slot' + 2i*8]`, store 16 B at `p`, `p += adv`; one checkpoint store `cp[g] = p` every four codes; a guard test
   every four codes, `p <= limit - 16 - 4 * max_adv`, which keeps every store of the group inside the block's slice
   for any program (malformed ones included). A failed guard sends the rest of the block to the shipped exact path.
   5.875 fused uops a code. A LONG code writes its true head and advances by its true length, so it leaves an exact
   hole `[p + 16, p + L)`.
4. *Mask.* Per page, LONG = sign of the tape value: 16 YMM loads, `vpacksswb`, `vpermq`, `vpmovmskb`, four u64
   words (46 uops a page, plus 16 for branch-free word transitions).
5. *Pass 2 (per batch of 4 pages, and before every 32 KiB CRC fold).* Walk the set bits (`tzcnt`, `blsr`;
   8 uops a LONG), recover `p = cp[j >> 2] + sum(adv of codes 4(j >> 2) .. j - 1)` (one u64 group load, three adv
   loads, a `cmov` select: 21 uops), load `adv` and `src`, then copy: 17..64 B as three 16 B pieces at
   `min(16, L - 16)`, `min(32, L - 16)`, `L - 16` (the head is already right); > 64 B the shipped 64 B loop and
   overlapping tail. One loop exit a batch.

**Exactness.** PROVED on the captures and on a bounded exhaustive domain; the general argument is written, not
Lean-checked. The target is the concatenation of tour words (`tourWords`/`tourReadout`,
`research/lean-bwt/LeanBwt/Cost.lean:427-545`; total length n by `spelledLength_eq`, `Cost.lean:536`). Argument: the
spans `[p_i, p_i + l_i)` partition the output; every pass-1 store of a later code starts at or after the end of the
current span, so the last pass-1 store covering a byte of an inline span is that span's own slot store (true bytes);
earlier overshoot is overwritten by it; a LONG span's first 16 bytes are its own head store, and pass 2 writes only
inside LONG spans, with true bytes, after the pass-1 stores of its batch and before the CRC fold; the next page's
first store covers the 15-byte page-end overshoot. `spell_csp_replay.py` replays every store byte for byte:
- 16/16 captures byte-identical, with the head variant and with a garbage-head variant (full bl64 fill); every
  32 KiB tile final when folded; no write at or past n;
- 4,259,520 bounded exhaustive cases (every sequence of up to 4 codes over 17 lengths 0..300, four start offsets,
  a following page, six limits including the tight end): 0 failures;
- 20,000 random multi-page programs with zero-length codes and batch sizes 1-8: 0 failures.

**Counts** (`spell_csp_replay.py`, head variant): checkpoint stores 0.2502 a code, slot stores 1.000 a code,
exact-path codes 2-3 x 10^-5, fill pieces 3.08 (x1) / 3.02 (held-out) a LONG, B (> 64 B) 38.1% / 15.9% of LONG,
64 B steps 0.981 a LONG on full x1 (0.844 on the captures, scaled by mean LONG length 99.8 / 85.8), batches 0.268
a page.

**Charged cost** (`spell_csp_price.py`; ms x1 at 4.881 GHz; floor = issue at 4 uops a cycle, realistic = the
shipped loop's measured 3.19 a cycle for pass 1 and 3.0 for the fill, pessimistic = an extra 0.4 cycles a code in
pass 1, 2.6 a cycle in the fill, 0.4 pass-2 mispredicts a LONG, one exit a page and transfer 0.7):

| item | floor | realistic | pessimistic | class |
|---|---:|---:|---:|---|
| pass 1, all 26.57 M codes (1.594 / 1.998 / 2.398 cycles a code) | 8.68 | 10.88 | 13.06 | PRICED |
| page mask and word transitions (62 uops a page) | 0.37 | 0.42 | 0.49 | PRICED |
| mask walk (8 uops a LONG) | 0.70 | 0.80 | 0.93 | PRICED |
| pass-2 fill: recovery, loads, exact copy (44.6 uops a LONG) | 3.90 | 5.20 | 6.00 | PRICED |
| pass-2 class and trip mispredicts (0.15 / 0.23 / 0.40 a LONG x 24.8 cycles) | 1.30 | 2.00 | 3.47 | UNKNOWN rate |
| LONG byte-volume residual (0.6 / 1.2 cycles a LONG) | 0.21 | 0.42 | 0.42 | PRICED |
| batch loop exits | 0.16 | 0.16 | 0.59 | PRICED |
| chase `pi` load (0 / 0.10 / 0.25 cycles a visit) | 0 | 0.54 | 1.36 | UNKNOWN slack |
| capture tables (7 uops a dictionary code) | 0.15 | 0.18 | 0.21 | PRICED |
| L1 pressure of +7 KB of tables (0.1 cycles a code) | 0 | 0 | 0.54 | UNKNOWN |
| guard tail on the shipped path (2,348 B a block beyond the shipped 4,096 B exact tail) | 0.04 | 0.03 | 0.01 | PRICED |
| **CSP total** | **15.51** | **20.62** | **27.08** | |
| **shipped in-loop** (24.86 M x 2.98 + 1.708 M x 46.8 cycles) | 31.55 | 31.55 | 31.55 | MEASURED |
| **saving** (x transfer) | **16.05** | **10.93** | **3.13** | |

Per unit, realistic: a short code 2.98 -> 2.00 cycles; a LONG visit 46.8 -> about 27.7 cycles (pass-1 slot 2.0, mask,
walk and batch exits 3.9, fill 14.9, mispredicts 5.7, bytes 1.2). The LONG part saves 19.1 cycles, which is the record's
ordering term (20.5) made exact at no extra floor; the short part (0.98 cycles a code) is the per-code test, shift
and loop overhead that the uniform pass no longer needs. Break-even: with every other item realistic, the bar needs
pass 1 at or below **2.063 cycles a code** (shipped 2.98; floor 1.594). Each 0.1 cycle a code is 0.54 ms x1.

Held-out regime (a corpus of the same output size with the 8 held-out captures' mix: m 48.88 M, 2.17 M LONG,
202,131 pages; PMU short 3.015, LONG 46.0): saving 24.60 / **16.62** / 4.38 ms; break-even pass 1 <= 2.60 cycles.

**State bookkeeping** (every unit charged, including those where nothing is saved):
- `pi` (u16 a dictionary code): built at capture (charged), read on **every** visit by the chase (charged on all
  26.57 M visits).
- `ClassTape`: same bytes and stores as today's tape; read once by pass 1, once more by the mask (charged on all
  pages, including the 2.8% / 12.3% with no LONG) and by the fill's group reload (charged a LONG).
- `ClassDict` (slot' 29 KB, adv 3.7 KB, src 1.8 KB a block): built at capture (charged), read by pass 1 and pass 2
  (charged); its extra L1 footprint is charged in the pessimistic column.
- `Ckpt` (u64 every 4 codes, 2 KB a batch): 0.25 stores a code on every code (in pass 1's uops), one load a LONG.
- masks (4 u64 a page), batch state, the guard tail (charged as a share of the saving), the CRC fold order (pass 2
  flushes first; no added work).

**Prior records and STOPs it could repeat.**
- L226 (PB2-PB4) was two-pass and branchless and lost 1.29-2.03x to CHAIN + MEM. CSP removes both binding costs:
  the length comes from a GPR u16 table whose address depends only on the code, so the dst chain is a 1-cycle GPR
  add; and there is no per-code side store (0.25 checkpoint stores a code, none on the chain); pass 2 touches only
  the 6.43% LONG codes.
- L245 (uniform 64 B) removed the LONG test but doubled the per-code store work (two YMM stores, about 48% split);
  CSP keeps one 16 B store a code.
- L212 (T2) lost because unrolling met LONG exits; pass 1 has no exit.
- L257's ceiling covers only the LONG visits' control flow. CSP's saving on the LONG visits (19.1 cycles x 1.708 M
  = about 6.7 ms realistic) lies within it. The rest (0.98 cycles x 24.86 M short codes = about 5.0 ms) comes from
  the per-code test, shift and loop overhead, which the record never priced as removable.
- L249 and the in-situ excess: the in-loop work is per code and per LONG; at ten workers the transfer is UNKNOWN.
  P6, the last in-loop change, transferred better than predicted (0.949 measured against 0.9771).
- C2 and spell-xmm8 were literal-specialised paths with branches or compaction; CSP has no literal special case.

**Novelty: new representation + new operation.** `ClassTape`/`ClassDict` are new: a class-ordered, signed,
pre-scaled code space in which the LONG class is the sign of the tape entry and every code's true advance is one u16
load. `LongFill` (exact hole fill from 1-in-4 checkpoints) is a new operation. The fact that makes it cheaper is that
a LONG code advanced by its true length in a test-free pass leaves an exact hole whose start a 1-in-4 checkpoint
recovers. The per-code class test, its 0.83 entry mispredicts a LONG and the per-visit bound checks therefore leave
the hot loop, and the sign of the pre-scaled code finds the holes with 62 SIMD uops a page. Control flow is removed,
not bytes: the output bytes and stores are as today, plus 0.25 checkpoint stores a code.

**Uncertainty 0.6, plausibility 0.40** that the net is at least the bar at ten workers. Pass 1's rate decides most
of it (P about 0.55 that it is at most 2.06 cycles a code at one thread). The others are the pass-2 mispredict rate
(UNKNOWN), the chase's slack for one load a hop (UNKNOWN) and in-situ transfer (UNKNOWN; store-buffer pressure rises by
about 24% more store entries, mostly L1-resident checkpoints).

**Witness.** From the repository root, Python 3 + numpy:
1. `python3 research/explorations/paid-inversion-climb/synth/C/scripts/spell_csp_census.py --json research/explorations/paid-inversion-climb/synth/C/scripts/out/spell_csp_census.json`
   (0.4 s): the census table above.
2. `python3 research/explorations/paid-inversion-climb/synth/C/scripts/spell_csp_replay.py --json research/explorations/paid-inversion-climb/synth/C/scripts/out/spell_csp_replay.json`
   (about 4 min): captures 16/16 exact in both variants; exhaustive 4,259,520 cases, 0 failures; random 20,000, 0
   failures; the counts above.
3. `python3 research/explorations/paid-inversion-climb/synth/C/scripts/spell_csp_price.py research/explorations/paid-inversion-climb/synth/C/scripts/out/spell_csp_census.json research/explorations/paid-inversion-climb/synth/C/scripts/out/spell_csp_replay.json --json research/explorations/paid-inversion-climb/synth/C/scripts/out/spell_csp_price.json`:
   x1 16.05 / 10.93 / 3.13, held-out 24.60 / 16.62 / 4.38, break-even 2.063 cycles a code.
4. `python3 research/explorations/paid-inversion-climb/synth/C/scripts/spell_csp_possible.py`: True, False, False,
   True.

**Next action** (cheapest step that raises or kills it, native lane). Use the `lv_pmu` harness
(`research/explorations/long-visit-residual/pmu-i9/`), which already replays the 233 x1 Open programs through the
production kernel under `perf stat`. Add pass 1 alone as a stream: 8x unrolled, `adv` u16 and pre-scaled signed
codes, 1-in-4 checkpoints, the guard. Count cycles a code warm at one thread.
- Kill if it costs more than 2.06 cycles a code.
- Raise if it costs at most 1.8.
- Then add the mask and pass 2, and compare whole-`emit` cycles and mispredicts with production on x1 and on c00/c07
  (exactness is already checked by the harness's CRC lines).

**Verdict: candidate.** The ceiling is 1.52x the bar and the realistic case sits on it. Its sign is decided by one
measurable number.

### S2 `classtape-shipped-loop` (sub-bar, kept for composition)

**Signature.** `ClassTape + ClassDict -> Output` with the shipped single-pass loop, root `Tour -> Output`. The new
representation is S1's steps 1-2 alone.

**Mechanism.**
- The shipped loop reads the pre-scaled signed code. This removes the `shl` for the x16 slot index.
- The LONG test becomes `test/js` on the code itself, instead of `cmp widths[w], 255` after a second dependent load.
  The entry branch therefore resolves one L1 load latency (about 5 cycles) earlier.
- Lengths come from `adv` (u16), and LONG descriptors from `src`/`adv` already validated at capture.
- This removes the per-visit slice bounds of `long_word`, but not the buffer-limit test.

**Replaces** `spell_inline_long_body`'s per-code index arithmetic and LONG decode. **Adds** S1's chase load and
tables.

**Saving (ms x1).**

| case | saving | components |
|---|---:|---|
| ceiling | 3.0 | `shl` 1 of 9.5 fused uops = 0.31 cycles a code = 1.71; the entry mispredict about 5 cycles shorter = 0.825 x 5 x 1.708 M = 1.44; less tables 0.15 |
| realistic | 1.2 | 0.7 of the uop share and half the penalty cut, less chase 0.54 and tables 0.18 |
| pessimistic | -1.1 | |

Held-out: about 2x on the per-code part.

**Classification.**
- Exactness: the shipped loop's exactness, unchanged (pure renaming of codes: `possible(["Tour"], ["ClassTape"])` =
  True).
- Novelty: new representation; it is S1's first build step and its fallback if pass 1 misses its break-even.
- Uncertainty 0.7, plausibility 0.25 (that it is worth at least 1 ms).
- Witness: as S1 (census code-space fit; PMU arithmetic in `spell_csp_price.py`'s inputs).
- Next action: measure it in the same `lv_pmu` run as S1's pass 1 (one more stream).
- **Verdict: marginal** (ceiling below the bar; composition only).

## 3. Cell conclusion

The map's conclusion priced the spelling loop by visits. The kernel-level target in this cell is the in-loop work,
31.5 ms x1 (154 M cycles); first touch, CRC, RLE1 and the in-situ memory excess are not reachable by any Tour -> Output
kernel.

What the map missed:
- The per-code LONG test is the obstacle to cheaper short codes as well as the source of the LONG mispredicts.
- A class-ordered, sign-coded tape with true advances lets one test-free pass place every word.
- An exact fill from 1-in-4 checkpoints then pays the LONG visits at about their present floor without the entry
  mispredicts.

S1 is the only body found whose charged ceiling (16.05 ms x1) clears the bar. Its realistic price (10.93) sits on
the bar, and one native measurement decides it: pass-1 cycles a code at most 2.06 at one thread warm. S2 is the
sub-bar fallback and composition element.

What is left after S1:
- Literal codes (82.6%) still cost one 16 B store each, and no branch-free literal path survives the record (C2,
  spell-xmm8, L35).
- If the core commits one 16 B store a cycle and a line-split store (15/64 = 23% of 16 B stores at random offsets)
  takes two, the store floor is 1.23 cycles a code: 26.57 M x 1.23 = 32.7 M cycles, plus 6.5 M for the LONG fill
  pieces. Against 154 M in-loop cycles, that caps any one-store-per-code body at about 114 M cycles saved (about
  23 ms x1). The commit rate is an assumption (UNKNOWN for the i9's two store ports); a higher rate raises the cap.
