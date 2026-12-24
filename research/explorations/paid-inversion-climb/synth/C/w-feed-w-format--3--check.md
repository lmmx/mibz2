# feed-w-format candidate 3 (`fmt-quartet-mask`): adversarial check

This checks candidate `fmt-quartet-mask` of [w-feed-w-format.md](w-feed-w-format.md) (section 2.3). The candidate
is a batched AVX2 `QuartetMask`, one bit per new seal code. It would replace the per-band
`swar_u128_has_interior_quartet` (interval_rle.rs:97-108, called at out_scratch_flat.rs:766-779) and the interior
scan of `scan_long_word_flags` (interval_rle.rs:114-151, called at :804-808). It writes one u32 band index per
new code, and `edited_length` would consume it in place of `interior_bands`.

- **BUILD-FREE.** Python 3 and numpy on the 16 shared captures and the three shared callgrind outputs. Nothing
  was compiled, and no corpus or capture was rebuilt. Source was read at /home/user/scratch/pic/base/src (pin
  10ffe9de12b6) and with `git show 3e28f5db:...`.
- **Units.** x1 CPU ms over the 233 Open blocks, route 10t_direct, release 0.5.35 (whole call 352.677, bar 10.58).
- **Evidence classes.**
  - PROVED: exhaustive check, or a counterexample through a simulation validated against callgrind.
  - PRICED: counts times cited prices.
  - SCREEN: a callgrind instruction share inside one priced stage. It is a work ratio, not a time.
  - UNKNOWN.
- **Separation.** Search effort is not decoder cost, and no body here has a wall time.

## Verdict: STOP

The candidate is refuted as stated, below the bar, and dominated by an in-place rewrite.

1. **The stated state is not exact (PROVED by counterexample).**
   - The seal deduplicates LONG words through `long_hash` in a 1,024-slot table (out_scratch_flat.rs:788-803).
   - On a hit it reuses the old code. It carries that code's flags in table bits 16-23 (:802, :816). It then
     pushes an `InteriorBand` for **every** band whose flags say interior (:844-851), dedup hits included.
   - So one LONG code can own many bands. On the x1 captures, 1,753 of 3,687 LONG bands (47.5%) are dedup hits.
   - "A u32 band index per new code" records only a code's first band. Every later band of a flagged LONG code is
     lost, and its rows' count bytes are never expanded. The output is short and the CRC check fails.
   - Witnesses, section 2.3:
     - natural blocks: 30, 39 and 321 missed expansions, all under the 4,096-hit cap with every guard clear;
     - a constructed block: 1,985 missed expansions, 91 bands.
   - The hole is latent on the 16 captures, because Wikidata's LONG words almost never hold a quartet.
2. **Fixing it is cheap and leaves the candidate well below the bar.**
   - The fix records every LONG band (band index and code) and filters them by the mask: 0.64M uops x1, 0.04 ms.
     With it the bodies are equal on all 20 blocks.
   - Repriced with the fix: ceiling **3.83 ms x1** (SCREEN at the stale seal stage price; 2.67 at the
     `elim_seal_band` price). Realistic saving **0.84-1.44** (central 1.1, 0.31% of the call).
   - Held-out proxy: ceiling 3.25 / 2.25, realistic 0.72-1.31.
3. **It repeats the seal-only stage STOP without removing its binding cost.**
   - The whole seal is 10.77 ms x1, 0.2 above the bar "even if deleted outright" (stops-b.md:65-67).
   - This body removes at most 0.378 of the seal's instructions and 0.240 of its simulated mispredicts.
   - It is also the floor body of the cell's own STOP, `fmt-cell-bound` (pool `w2`; w-feed-w-format.md section
     2.1, row 5a+5b: "one batched quartet test a band").
4. **Recombination.**
   - The shipped SWAR already computes exactly the predicate the grammar fact names: three shifts for "four equal
     bytes, count byte inside the code".
   - The saving comes from SWAR versus SIMD instruction counts. A SIMD rewrite of the same two tests in place
     prices the same, 0.76-1.47 against 0.84-1.44 ms. It has no new state, no second pass and no exactness hazard.
   - The batching itself is worth at most the 0.2 ms of per-word loop exits that the contiguous LONG scan avoids.

## 1. Reproduction of counts and prices

`fmt_bound.py` reruns byte-identically: interior tests 19,196,622 Ir x1, share 0.352, 1.31 ms at IPC 3, SCREEN
2.71-3.79, ceiling 3.16. My own code (fmtqm_check.py) re-ran the shipped seal. It uses `bands_census.shipped`,
the validated re-implementation of out_scratch_flat.rs:487-870, with the exact RleMeta collection of :738-853
and the `long_hash` dedup table. On b1/b51/b379 it reproduces every callgrind branch count that the replaced
lines expose, exactly:

| counter (b1 / b51 / b379) | simulation | callgrind |
|---|---|---|
| inline bands (line 745 Ir) | 841 / 1,858 / 2,649 | 841 / 1,858 / 2,649 |
| non-literal bands (Bc :743) | 1,326 / 2,368 / 3,360 | same |
| SWAR tests, wlen >= 4 (Bc :767) | 328 / 870 / 1,258 | same |
| LONG bands (:786 Ir / 2) | 485 / 510 / 711 | same |
| table slot nonzero (Bc :798) / equal-length compares (Bc :799) | 252, 217 / 283, 253 / 392, 342 | same |
| new LONG words, scans (Bc :804) | 273 / 259 / 386 | same |
| scan loop iterations (Bc :141) / + exits (Bc :140) | 2,154, 2,427 / 1,551, 1,810 / 1,602, 1,988 | same |

Per-unit work from those lines is deterministic:

| line(s) | per-unit work |
|---|---|
| SWAR :97-108 | 50.0 Ir a test, Bc 0 |
| `wlen >= 4` :766 | 2 Ir an inline band; 0.290 simulated mispredicts an inline band (1,551 over 5,348) |
| :767-768 | 3 Ir a test |
| `scan_long` interior :128-149 | 31.29 Ir a check16 call |
| `scan_long` suffix :117-127 | 5.14 Ir a word; it **stays** (needed for suffix bands and dedup flags) |
| frame and call :114, :150-153, :804-805 | 28 Ir a new LONG word |
| :844 | 1 Ir a LONG band |
| loop exit :140 | 1.086 simulated mispredicts a new LONG word |

Scaling. The inventor scaled by m. I scale by the population band mix (map/code.md 5.8: 1,124.5 short and 458.7
long bands of 3,553 a block), with the 8 x1 capture blocks' per-band ratios. That gives these x1 counts:

| x1 unit | count |
|---|---:|
| inline bands | 262,008 |
| SWAR tests | 111,549 |
| LONG bands | 106,877 |
| new LONG words | 56,062 |
| check16 calls | 418,290 |
| new LONG bytes | 5.30M (the inventor's estimate: 6.4M) |
| new codes | 318,070 (not 827,858: literal bands make no code) |

| quantity (x1) | inventor | this check | class |
|---|---:|---:|---|
| removed Ir | 19.20M (incl. the suffix part; excl. :766-768, :844) | 20.42M (half the frame) / 21.20M (whole frame) | PRICED (callgrind ratio x counts) |
| removed, IPC 3 / IPC 4 | 1.31 / — | 1.39 / 1.05 | PRICED |
| removed mispredicts | not charged | 138.7k simulated x 3.65 ns = 0.51 ms (callgrind's predictor is a proxy; i9 rate UNKNOWN, 0.25-0.51 used) | PRICED (proxy) |
| removed, SCREEN | 0.352 x 10.766 = 3.79 | 0.378 x 10.766 = 4.07; x 7.70 (band price) = 2.91 | SCREEN |
| new inline pass | 827,858 x 7.5 uops | floor 262,008 inline lanes x 7.5; realistic all 318,070 new-code lanes x 12.5 (load, 3 vpsrldq, 3 vpcmpeqb, 2 vpand, lens broadcast and signed compare 3, and, movemask, bit pack 2.5, loop 1) | PRICED |
| new LONG pass | 6.4M B x 0.19 uops | floor 5.30M x 0.19; realistic 5.30M x 0.40 (4 loads, 3 compares, 2 ands, movemask, store a 32 B; prefix popcount) + 56,062 x 12 (range test) | PRICED |
| band index per new code | 0.2 ms (827,858 stores) | 318,070 x 1.5 uops = 0.03 ms | PRICED |
| exactness fix: list of LONG bands | missing | 106,877 x 6 uops = 0.04 ms | PRICED |
| new work total | 7.4M uops, 0.43 + 0.2 ms | floor 4.09M uops = 0.24 ms; realistic 7.89M = 0.46 ms (3.5 uops a cycle) | PRICED |
| second read of inline16, spelling and lens | overlapped | 10.7 MB x 0.006 ns/B = 0.064 ms, inside the uop charge | PRICED |
| **ceiling** | 3.2 | **3.83** (stale stage) / 2.67 (band price) | SCREEN - floor |
| **realistic** | 0.7-1.5 | **0.84-1.44**: IPC 4 + half the mispredicts, or IPC 3 + all of them, minus the realistic new work | PRICED |

The stale stage price and the SCREEN share both favour the candidate. The seal's own IPC is about 1.56
(960,753 Ir over 13,697 bands at 9.3 ns). Even at that IPC the removed Ir cost only 2.78 ms, plus 0.51 of
mispredicts. That is why the 3.83 ceiling is optimistic.

## 2. Exactness

### 2.1 The predicate (PROVED, exhaustive)

| check | cases | result |
|---|---|---|
| Inline: the candidate's lane test (x == vpsrldq(x, 1, 2, 3) with zero fill, AND, mask i < len - 4) against the definition and the shipped u128 SWAR, every 16-byte binary array at every len 5..16 (bytes past len act as tape garbage) | 786,432 | 0 mismatches |
| Inline: the same, random 3-letter arrays | 200,000 | 0 mismatches |
| LONG: the contiguous 32-byte scan (quartet-start bitmap plus a per-word prefix count over [start, end - 5]) against the definition and the literal 13-stride u128 scan, every binary word of length 17-19 (shipped scan at 17-18) | 917,504 | 0 mismatches |
| LONG: random words of length 21-300 | 20,000 | 0 mismatches |

There is one implementation hazard. A LONG slot in `inline16` is `long_slot(start, end)` (open.rs:3020-3025),
and its bytes 8..15 are zero.

- With an unsigned length compare, the lane test flags 1,000 of 1,000 LONG slots.
- With vpcmpgtb on (len - 4) as a signed byte, LONG = 255 becomes -5 and the lane drops out for free.

This affects cost only, never exactness: step 4 re-scans every flagged word (interval_rle.rs:554-578). The
realistic charge processes every new-code lane.

### 2.2 The state (REFUTED)

The candidate's consumer maps each flagged code to the band its u32 index names. The shipped consumer walks
`interior_bands`, which holds every band whose code is flagged (:772, :845). These are the same only if no
flagged code has two bands. Inline codes are never deduplicated, so each has one band. LONG codes are
deduplicated, so a code can have many. The shipped code carries the interior bit through the table to every
later band (:797-802, :816, :844-851).

On the 16 captures the hole is latent: missing bands = 0 everywhere.

- x1 has 4 interior bands (36 hits), all inline.
- dev has 4: 3 inline and 1 new LONG.
- No dedup-hit LONG band holds a quartet.

These blocks show it:

| block | n | count bytes | guards | shipped interior bands / hits | candidate | missed |
|---|---:|---:|---|---:|---:|---:|
| x1-b1 entities as a JSON-lines dump, entity 10 pretty-printed (json.dumps indent=2), RLE1-encoded; nothing planted (sha256 5e9c8b15...) | 770,065 | 2,206 | all clear, under 4,096 | 70 / 2,158 | 68 / 2,119 | 2 bands, **39** expansions |
| same, entities 17, 11, 1 (sha256 4b2adca5...) | 774,576 | 2,862 | all clear | 103 / 2,826 | 87 / 2,505 | 16 bands, **321** |
| same, entity 6 (sha256 608c0e68...) | 768,094 | 1,909 | all clear | 59 / 1,868 | 58 / 1,838 | 1 band, **30** |
| x1-b270 with `!!!!\x03` planted at offset 62 of its most shared LONG word (129 bytes, 54 bands) at all 2,045 occurrences; natural RLE1, rle1(unrle1(T)) = T (sha256 75275e63...) | 900,000 | 2,065 | all clear | 95 / 2,045 | 4 / 60 | 91 bands, **1,985** |

- "Guards" are the text-side tests of edited_length (interval_rle.rs:580-628): no count byte equal to its letter,
  no next-door quartet, no count byte in the first 4 bytes, and fewer than 4,096 hits. All clear means the
  shipped body accepts the block and is exact.
- The candidate accepts with fewer hits, so its output is short by the missed expansions and the CRC check fails.
- For every block, the simulated bands equal the tour's reference rows (`bands_census` exactness test,
  sim_exact_vs_tour = true).
- indent=4 is not used as a witness. Its 36-space indents give a count byte equal to `' '`, which Guard B
  refuses, so the shipped body would decline too.

**Fix.** Push (band index, code) for every LONG band in the seal, and after the mask pass keep the bands whose
code is flagged. It is equal to the shipped `interior_bands` on all 20 blocks (`fixed_equal`), at 0.04 ms x1.

### 2.3 Other classes searched

Periodic and multi-cycle blocks, the primary row, the LIMIT cut and block edges change strips and bands. The
predicate is a function of a code's bytes alone, so these can matter only through the band-to-code map. That
map is the hole found above, and the fix covers it for any band structure.

Wrap-around seams and an unfinished terminal quartet are refused by Guard A (interval_rle.rs:585-597) on both
bodies. The 5-run case (count == letter) gives the same predicate on both bodies and is refused by Guard B
(:612).

The fallback is unchanged. A block that declines (refusal, 4,096 cap) declines on both bodies with the fix. A
block the shipped body declines but the unfixed candidate accepts is a further error mode of the stated state.

## 3. Charges the inventor missed, both directions

- **For the candidate.**
  - The removed `wlen >= 4` branch at :766: 2 Ir and 0.29 simulated mispredicts an inline band.
  - The `scan_long` loop exits: 1.09 a new LONG word.
  - Together 0.25-0.51 ms. The inventor charged no mispredicts on either side.
- **Against the candidate.**
  - The suffix part of `scan_long` stays (0.29M Ir); the inventor counted it as removed.
  - The exactness fix costs 0.04 ms.
  - The pass sees every new-code lane, LONG slots included: 318,070 lanes.
  - New unsafe AVX2 code needs B5 review. interval_rle.rs is `#![forbid(unsafe_code)]`, so the pass must live
    in a reviewed kernel module.
- **Neutral.** No first touch, CRC, RLE1 output or fallback work changes. The candidate draws on neither Pass 1,
  the run records nor `ret_start`. #3940 head 3e28f5db has the same two producers (out_scratch_flat.rs:770, 808,
  826) and the same consumer, so the prices hold there unchanged.

## 4. Prior STOPs

| STOP | relation |
|---|---|
| Stage-level seal-only consequence (stops-b.md:65-67) | Repeated. Its binding cost (the whole seal is about the bar) is not removed. |
| w2 / `fmt-cell-bound` (w-feed-w-format.md section 2.1) | This body is the batched quartet test that w2 uses as its floor for the unowned RLE1 piece. Contained in it. |
| L239 R1 (stops-c.md:404-407: certify clean LONG interiors at seal) | Related, not repeated: the opposite direction, seal certificates for later consumers. BOOK. |
| L30 (stops-a.md:572-579: inline RLE1 FSM plus WordMeta, 5.25 ms build) | Word-level RLE1 metadata has a price. Not repeated. |

## 5. Novelty and duplicates

- **Recombination: true.** The body defers a known test into a post-pass and re-implements it with SIMD instead
  of SWAR.
  - The stated fact, "the exact-quartet RLE1 grammar", is already what the shipped SWAR computes.
  - The lane-per-code layout is already what it reads, since arr is the 16-byte code.
- **The batching adds no value.** A SIMD rewrite in place prices the same, as section C of the script shows:
  - an SSE test on arr for every inline band, branchless length mask, 13 uops;
  - an AVX2 scan of the just-written LONG bytes, 0.34 uops/B plus 8 a word, with one loop exit a word;
  - 5.66M uops = 0.33 ms plus 0.21 ms of exits, for a saving of 0.76-1.47 ms;
  - it needs no `QuartetMask`, band index, LONG band list or consumer change.
- **The `QuartetMask` type.** It is a code-keyed re-encoding of `interior_bands`. It needs per-band state to be
  exact, so it is not a cheaper artefact.
- **Duplicate:** w2. This mechanism is the floor body inside w2's row-5 bound. It is not w1 (held-out class
  transfer).

## 6. Held-out regime

The 8 distinct-dev blocks are the proxy, with the same 827,858-band scale for comparison.

| quantity | held-out | x1 |
|---|---:|---:|
| bands a block | 5,180 | 3,404 (x1 sample) |
| inline share | 0.451 | 0.353 |
| SWAR tests a band | 0.193 | 0.150 |
| new LONG words a band | 0.053 | 0.071 |
| new LONG bytes a band | 3.78 | 6.72 |
| removed Ir a band | 0.87 of x1 | — |
| removed work a block | 1.26-1.32x x1 (population or sample x1 bands a block) | — |
| ceiling | 3.25 (2.25 at the band price) | — |
| realistic | 0.72-1.31 | — |
| share of the call | about 0.3% | about 0.3% |

## 7. Plausibility, uncertainty, next action

- **Plausibility 0.002** that a body of this shape saves 10.58 ms x1 and held-out. A seal-only body is capped
  by the 10.77 ms seal, and this one removes at most 0.38 of the seal's work.
- **Uncertainty 0.1.** The verdict is robust; the 1.1 ms point estimate is uncertain by about ±0.5 ms.
- **Next action.** Do not refine this toward the bar. For a composition patch, fold in the in-place SIMD
  rewrite of the two shipped tests and keep `interior_bands` as the consumer's state.
- **If any batching is kept,** record every LONG band, not one band per new code.
- **The cheapest step that would raise or kill even the composition piece** is the inventor's own timing of the
  seal with `rle_meta.enabled` forced off and on over the 233 blocks. The difference bounds all metadata. Below
  1.5 ms x1, drop the piece.

## 8. Witness

Run from /home/user/mibz2:

```
python3 research/explorations/paid-inversion-climb/synth/C/scripts/fmtqm_check.py
python3 research/explorations/paid-inversion-climb/synth/C/scripts/fmt_bound.py   # inventor's script, reproduced
```

- **Script.** fmtqm_check.py, sha256 2c1dabef7a64f130..., about 15 s.
- **Outputs.** out/fmtqm_check.json (sha256 ebe1a7639750be33...) and out/fmtqm_check.log (sha256
  e1ffb600a23e248d...).
- **Inputs.**
  - Captures: the 16 blocks per captures/MANIFEST.json, pin 10ffe9de12b6.
  - Callgrind: /home/user/scratch/pic/calib/cg-b1.out, cg-b51.out and cg-b379.out (sha256 15d982666542eb5b,
    4c2f5ff1db034ebe, 9ac53f772004dfe5).
  - Scripts: bands_census.py, fmt_cg_lines.py, captures/derive.py.
- **Key output lines.**

```
A  A1_inline binary 786,432 / random 200,000: 0 mismatches; A2 LONG slots flagged: signed 0, unsigned 1000/1000;
   A3_long binary 917,504 / random 20,000: 0 mismatches
validation: every counter of section 1 equal on b1, b51, b379
B  16 captures: missing_bands 0, fixed_equal true (x1 interior bands 4, dev 4; LONG dedup hits 1,753/3,687 x1)
C  x1: removed Ir 20.42M (21.20M), IPC3 1.394 ms, IPC4 1.046, simulated Bcm 138.7k = 0.506 ms; SCREEN 4.069
   (stage) / 2.910 (band price); new 0.239 floor / 0.462 realistic; ceiling 3.829 / 2.670; est [0.837, 1.439];
   in-place SIMD est [0.763, 1.467]; dev: ceiling 3.248 / 2.246, est [0.716, 1.307]
D  x1-b270 planted: 95 shipped vs 4 candidate interior bands, 1,985 missed expansions, guards clear, fixed equal
D2 natural indent=2: missed 39 / 321 / 30 expansions, guards clear, under 4,096, fixed equal
```
