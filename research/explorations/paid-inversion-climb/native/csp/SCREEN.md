# Screen: native CSP body (tier L), paired kernel timing on the VM

Timer record for the native lane of `explore--paid-inversion-climb` (INV = this investigation's directory).
Body: S1 class-split page spelling (`synth/INV1/spelling.md` section 2), patch `native/csp/cand_kernel.py`,
built and reviewed in `BUILD.md` and `REVIEW.md`. Harness: `hole_replay` (map/harness.md 4.1-4.5).

**Verdict: STOP.** The body is faster on this VM, but by a fraction of what the bar needs. On x1 the tier-L
ratio is 0.9717 [0.9483, 0.9957] (default) and 0.9847 [0.9659, 1.0040] (jcc32). The bar needs an upper
bound of at most 0.845 at the pessimistic transfer (0.916 at the optimistic one). Held-out points are
0.9719 and 0.9794. Even the most favourable end of either x1 interval, taken at full transfer
(VM = i9), saves 8.81 ms x1, which is below the 10.58 ms bar. The projected charged saving is 1.0-3.6 ms x1
at the recorded spelling transfers (points, both layouts).

## 0. Gates

- **Gate 1 (independent climb check):** `synth/INV1/spelling--1--check.md` is present. Its verdict is
  **marginal**. It finds the body exact (no counterexample in 926,084 bounded-exhaustive cases and
  20,000 random programs, 16/16 captures byte-exact). Its checked ceiling is **15.15 ms x1**, which is at
  or above the 10.58 bar. Its realistic estimate is about 7.7 ms (band 6.6-10.3). It neither STOPs the
  body on exactness nor puts the ceiling below the bar, so the screen runs (as native/README.md records).
- **Gate 2 (native review):** `REVIEW.md` verdict **pass**.

## 1. Objects timed

No build was made for this screen. The binaries are the reviewed ones, and every hash was re-checked
before timing:

| binary | sha256 | identity |
|---|---|---|
| `/home/user/scratch/pic/kernel/ref/hole_replay-default` | `3decb6775d02d8fe7cd669a44f741833353196a9a2833555e194f4df51ce9a4e` | pin 10ffe9de12b6 + `map/harness-kit/kernel_patch.py` (`d08f02b2...`); all three arms shipped |
| `/home/user/scratch/pic/kernel/cand-csp-final/hole_replay-default` | `98bdbd3f57123691d5dce2842f91abb05f2c611e43f722177920831e84996210` | + `native/csp/cand_kernel.py` (`e8fa2dbd...`); candidate.rs `7e9dd3d7...` |
| `/home/user/scratch/pic/kernel/cand-csp-final/hole_replay-jcc32` | `803f37bc167408464773c5dcf2659796c04687a2feab23b7bcdcc1ed1a186f07` | same tree, JCC-32B flags of 4.3 |
| (`ref/hole_replay-jcc32`, not timed) | `4b2c1cc52af7c01910b883068d6a86472d1ac07445981d31c522cb63d134a4f4` | |

Each `cand-csp-final` binary equals the hash the review rebuilt byte for byte from its own tree, and both
differ from ref's, so the H1 hazard (REVIEW.md section 5) did not affect these objects. `diff -rq ref/src
cand-csp-final/src` lists only `src/open/hole_replay/candidate.rs`. No `CSP_*` hook variable was set during
timing.

## 2. Machine and discipline

- VM: 4 vCPU (Xeon @ 2.30 GHz, 1 thread a core), 48 KiB L1d and 2 MiB L2 a core, 504 MiB L3 (map/harness.md
  F12). THP `madvise`, mTHP sizes `never`; the replay sets `PR_SET_THP_DISABLE` itself (4 KiB faults).
  There are no core-cycle counters (TSC only), so the inventor's pass-1 criterion (at most 2.06 i9 cycles a
  code) cannot be measured here. The paired tier ratio decides.
- Every timed cell ran through `native/csp/screen_cell.sh`. It does the following:
  - holds `flock /home/user/scratch/pic/timing.lock` for the whole cell;
  - waits, holding the lock, until the one-minute load average is below 1.0 (60 s retries; no cell
    had to wait);
  - pins the replay with `taskset -c 3`;
  - records the command, the binary's sha256, UTC start and end, the load average at start and end, and
    (from cell 2 on) the `/proc/stat` cpu line at both ends.
- Steal time over the session was 7,089-7,120 ticks in total, at most 5 ticks during a cell.
- Cells ran serially. No other timing ran in between, and no build ran during the session.

## 3. Commands

From `/home/user/mibz2`, with `P=research/explorations/paid-inversion-climb/native/csp`,
`R=/home/user/scratch/pic/kernel/ref`, `F=/home/user/scratch/pic/kernel/cand-csp-final`:

```sh
sha256sum $R/hole_replay-default $R/hole_replay-jcc32 $F/hole_replay-default $F/hole_replay-jcc32
diff -rq $R/src $F/src
# each line below runs:  flock timing.lock; wait load1 < 1.0; taskset -c 3 BIN CORPUS L 18 [OPTS] > $P/runs/NAME.out
sh $P/screen_cell.sh aa-ref-x1-L-default        $R/hole_replay-default corpora/wikidata.bz2 18                 # 1  VOID
sleep 240   # quieter window
sh $P/screen_cell.sh aa-ref-x1-L-default-retry  $R/hole_replay-default corpora/wikidata.bz2 18                 # 2
sh $P/screen_cell.sh cand-x1-L-default          $F/hole_replay-default corpora/wikidata.bz2 18                 # 3
sh $P/screen_cell.sh cand-x1-L-jcc32            $F/hole_replay-jcc32   corpora/wikidata.bz2 18                 # 4
sh $P/screen_cell.sh cand-ho4-L-default         $F/hole_replay-default corpora/pic-distinct-heldout.bz2 18 --every 4   # 5
sh $P/screen_cell.sh cand-ho4-L-jcc32           $F/hole_replay-jcc32   corpora/pic-distinct-heldout.bz2 18 --every 4   # 6  VOID
sleep 300   # quieter window
sh $P/screen_cell.sh cand-ho4-L-jcc32-retry     $F/hole_replay-jcc32   corpora/pic-distinct-heldout.bz2 18 --every 4   # 7
python3 -I $P/screen_stats.py $P/runs/aa-ref-x1-L-default.out $P/runs/aa-ref-x1-L-default-retry.out \
  $P/runs/cand-x1-L-default.out $P/runs/cand-x1-L-jcc32.out $P/runs/cand-ho4-L-default.out \
  $P/runs/cand-ho4-L-jcc32.out $P/runs/cand-ho4-L-jcc32-retry.out --json $P/runs/stats.jsonl > $P/runs/stats.txt
```

The harness runs one untimed warm-up round followed by 18 timed rounds. Each round runs the arms
shipped, aa (a second shipped instance, the A/A control) and cand, in ab.rs `arm_order`. Defaults are depth 4,
a fresh `mmap` output a pass, and a CRC, length and hash check at every pass. In the ref binary the cand arm
is also shipped. Raw output: `runs/*.out` (JSON lines plus `#` lines). Statistics: `runs/stats.txt` and
`runs/stats.jsonl`. `screen_stats.py` recomputes every ratio from the JSON rows with the replay's own
t table, and its output matches the replay's `#` summary in every cell.

## 4. Results per cell

Ratios are geometric means of the 18 paired per-round ratios to `shipped`, with two-sided 95%
Student-t intervals (t = 2.110). Medians are over the 18 timed passes, in VM ms a pass. "Timed" =
chase + finish (construct is untimed in tier L); the chase is the replay's `plan` part.

| # | cell | start UTC | load start / end | aa/shipped | A/A (4.5) | cand/shipped timed | chase | finish | median ms shipped / aa / cand | bad | hash |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | ref x1 default | 20:38:46 | 0.06 / 0.33 | 0.9750 [0.9514, 0.9991] | **VOID** | (shipped) 0.9769 [0.9502, 1.0044] | 0.9741 | 0.9777 | 165.655 / 158.673 / 159.031 | 0 | `7f50c5945f078952` |
| 2 | ref x1 default, retry | 20:44:43 | 0.00 / 0.29 | 1.0030 [0.9884, 1.0177] | valid | (shipped) 0.9969 [0.9829, 1.0111] | 0.9910 | 0.9984 | 157.782 / 158.700 / 158.147 | 0 | `7f50c5945f078952` |
| 3 | cand x1 default | 20:45:05 | 0.29 / 0.49 | 1.0002 [0.9778, 1.0232] | valid | **0.9717 [0.9483, 0.9957]** | 1.0454 [1.0126, 1.0794] | 0.9535 [0.9321, 0.9754] | 159.296 / 161.047 / 156.841 | 0 | `7f50c5945f078952` |
| 4 | cand x1 jcc32 | 20:45:27 | 0.45 / 0.57 | 0.9935 [0.9789, 1.0083] | valid | **0.9847 [0.9659, 1.0040]** | 1.0708 [1.0381, 1.1046] | 0.9634 [0.9476, 0.9795] | 154.183 / 152.213 / 151.469 | 0 | `7f50c5945f078952` |
| 5 | cand held-out /4 default | 20:45:49 | 0.61 / 0.76 | 0.9972 [0.9651, 1.0304] | valid | **0.9719 [0.9440, 1.0006]** | 1.1329 [1.0882, 1.1794] | 0.9170 [0.8941, 0.9404] | 211.244 / 212.543 / 203.255 | 0 | `8c303b0732373310` |
| 6 | cand held-out /4 jcc32 | 20:46:20 | 0.76 / 0.86 | 0.9841 [0.9465, 1.0232] | **VOID** | 0.9549 [0.9194, 0.9917] | 1.0835 [1.0088, 1.1637] | 0.9115 [0.8894, 0.9342] | 220.718 / 220.745 / 214.386 | 0 | `8c303b0732373310` |
| 7 | cand held-out /4 jcc32, retry | 20:51:55 | 0.01 / 0.40 | 1.0098 [0.9953, 1.0246] | valid | **0.9794 [0.9646, 0.9945]** | 1.1483 [1.1249, 1.1722] | 0.9232 [0.9107, 0.9360] | 205.124 / 207.100 / 200.083 | 0 | `8c303b0732373310` |

- x1 is 233 of 233 programs (209,691,304 B). Held-out `--every 4` is 251 of 1,001 programs
  (225,899,463 B).
- Hashes equal the review's (`7f50...` x1, `8c30...` held-out every 4). Minor faults are 51,195-51,256 a
  pass on x1 and 55,152 on held-out, the same in every arm.
- Validity uses the 4.5 rule: the aa interval contains 1.000 and its point lies in [0.985, 1.015]. Cell 1 fails
  both parts. Cell 6's point is 0.9841. Each was retried once in a quieter window (load 0.00-0.01 at the start),
  and both retries are valid. v2 is still pending (not frozen). For information, its [0.98, 1.02]
  window would pass cell 6 and still fail cell 1.
- The A/A per-round sd(log) of the timed ratio was 2.9-7.8% across the seven cells. That gives
  18-round half-widths of 1.4-3.9%, inside the range map/harness.md 3.3 priced, and 2 of 7 cells VOID
  under the 4.5 window.
- Signs agree across both layouts and both populations (every decision-cell point is below 1), as 4.5
  requires. The x1 jcc32 and held-out default intervals contain 1.

## 5. Whole-call terms (three quantities kept apart)

**Search effort.** Seven timed cells, two of them VOID and each retried once. That is 7 x 19 rounds x
3 arms = 399 passes, about 2.5 min of timed process time, in 20:38:46-20:52:21 UTC including 9 min of
quiet-window waits. No build was made.

**VM kernel ms** (a pass, decision cells; `(1 - gm) x shipped median`, then the median difference). The
chase and finish columns are the median differences cand - shipped.

| cell | saving (gm) | saving (median diff) | chase cand - shipped | finish cand - shipped |
|---|---:|---:|---:|---:|
| x1 default | 4.50 | 2.46 | +1.99 | -4.19 |
| x1 jcc32 | 2.36 | 2.71 | +1.89 | -4.50 |
| held-out /4 default | 5.93 | 7.99 | +6.63 | -14.62 |
| held-out /4 jcc32 (retry) | 4.22 | 5.04 | +7.29 | -11.81 |

**Projected charged x1 ms** = (1 - r) x 170.4 tier-L model ms x1 x transfer. Intervals follow from the
ratio's 95% interval. The bar is 10.58 ms x1.

| cell | ratio r | transfer 0.40 (needs r <= 0.845) | transfer 0.74 (needs r <= 0.916) | full transfer, reference only (needs r <= 0.938) |
|---|---|---:|---:|---:|
| x1 default | 0.9717 [0.9483, 0.9957] | 1.93 [0.29, 3.52] | 3.56 [0.54, 6.52] | 4.82 [0.72, 8.81] |
| x1 jcc32 | 0.9847 [0.9659, 1.0040] | 1.04 [-0.27, 2.33] | 1.93 [-0.50, 4.31] | 2.60 [-0.67, 5.82] |
| held-out /4 default | 0.9719 [0.9440, 1.0006] | 1.91 [-0.04, 3.81] | 3.54 [-0.08, 7.06] | 4.79 [-0.10, 9.54] |
| held-out /4 jcc32 | 0.9794 [0.9646, 0.9945] | 1.40 [0.37, 2.42] | 2.59 [0.69, 4.47] | 3.50 [0.93, 6.04] |

No cell clears the bar at either transfer, by point or by bound. Applying the held-out ratio to the x1
tier milliseconds follows the decision bar's convention.

## 6. Verdict

**STOP.** QUALIFY requires the x1 upper 95% bound to be at most 0.845 (pessimistic transfer) in both layouts:
the bounds are 0.9957 and 1.0040. MARGINAL requires at least the points: the x1 points are 0.9717 and 0.9847, and
the held-out points 0.9719 and 0.9794. Even at the optimistic transfer (0.916) and at full transfer (0.938),
no point and no interval end of a valid cell clears the bar.

Reading, as information and not a further verdict:
- **Spelling side.** The finish (pass 1, page mask, pass 2, CRC, first touch) is faster: 4.7% / 3.7% on
  x1, and 8.3% / 7.7% on held-out every 4. Reweighted by the model's spell+check 127.8 ms, that is
  5.9 / 4.7 model ms x1 at full transfer. This is below the check's Model B spelling-side saving before
  tax (LONG 5.15 + short 4.82 = 9.97 ms x1, no margin).
- **Chase side.** The chase pays for the `pi` load and the capture-time class tables: +4.5% / +7.1% on
  x1, and +13% / +15% on held-out. That is 1.9-2.0 VM ms a pass on x1, about 42-48% of the finish saving
  there (45-62% on held-out). The check priced chase plus tables at 0.72 ms x1 (pi band 0-1.36). The
  128 KiB `pi` table (REVIEW.md N1, against the check's suggested 4 KB remap of the sentinel) is a
  candidate cause; this screen does not separate it. On the i9's 256 KiB L2 the chase side is unlikely
  to be cheaper than on this VM's 2 MiB L2 (F12).
- Against the check: its realistic estimate of about 7.7 ms x1 (6.6-10.3, one-thread count-warm, tau 1) is
  above the measured full-transfer points (4.8 / 2.6) and well above the projected 1.0-3.6. The check's own
  verdict ("keep it for composition; do not give it a solo native build") is consistent with this result.

## Files

- `native/csp/screen_cell.sh`: the cell runner (lock, load gate, pin, provenance).
- `native/csp/screen_stats.py`: the statistics and conversions.
- `native/csp/runs/{aa-ref-x1-L-default,aa-ref-x1-L-default-retry,cand-x1-L-default,cand-x1-L-jcc32,cand-ho4-L-default,cand-ho4-L-jcc32,cand-ho4-L-jcc32-retry}.out`:
  raw replay output (JSON lines).
- `native/csp/runs/stats.txt` and `runs/stats.jsonl`: per-cell statistics.
