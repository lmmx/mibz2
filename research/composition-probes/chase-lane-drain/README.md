# Lanes that walk nothing: the drain of Open's twelve-lane chase

Claim: `decoder-composition--chase-lane-drain`. Mechanism: `anchor-surplus-against-lane-drain`.
Base: `origin/master` at `c7ba0e54` (0.5.35 kernels). No `src/` change on this branch.

## 1. Question and paper estimate (written before any count or timing)

`Arena::run_out_u16_const_bits::<BITS, 12>` cuts the tour at `N = 96` rows, starts twelve segments
and hands a finished lane the next one, in quanta of `Q = 32` steps. Two kinds of lane-step do no
work:

- **drain:** when no segment is left, a lane whose segment ends stays idle until the longest
  residual finishes;
- **overrun:** a segment that ends inside a quantum spins on its sentinel to the quantum's end.

The anchors sit at evenly spaced *rows*, so along the *tour* the segment lengths are close to
exponential with mean `m/N`. The residual at the moment the supply runs out is again exponential,
so the drain lasts `H_L * m/N` rounds where a full load would need `m/N`. With `W` lane-steps per
visit:

    W(L, N, Q) - 1  =  L (H_L - 1) / N  +  Q N / (2 m)

For `L = 12`, `N = 96`, `Q = 32`, `m = 114,024` that is `0.263 + 0.013 = 0.276`. At `L = 8` it was
0.157: widening the chase from 8 to 12 lanes raised the waste it did not price.

Ceiling: chase is 11.5% of the fresh ten-thread CPU (`10t_direct`, 0.5.33 stage counters). Removing
all of the waste is worth at most `0.115 * 0.276 / 1.276 = 2.5%` of the call. The realisable part
is smaller, because each extra anchor also pays a refill, a page tail and a spelling boundary.

**Why this is not the December anchor test.** `2026-12-10-anchor-cost-claude.md` closed extra
anchors for the four-lane walk because its packed tails were stitched by `memcpy`, and said it
would reopen if tails were joined without copying. The deferred tour does that: segments are read
in tour order straight from their pages. That record also had 16 anchors for 4 lanes.

## 2. Frozen rules

- **Inputs.** Training: the Wikidata windows `w00` to `w05`. Held out: `w06` to `w11`, and the first
  150 blocks of the distinct prefix chunk `c07`. Only training chooses `(N, Q)`.
- **Arms.** `N` in {96 (shipped), 144, 192, 288, 384}; `Q` in {32 (shipped), 16}. `L = 12` fixed.
- **Step 1, count.** Exact lane-steps for each arm. Stop if the shipped waste is under 10%.
- **Step 2, constructor.** Cycles of `Program::record` (planting, chase, refill, page chain),
  then of `Program::emit` (which pays the extra boundaries), on the real route.
- **Step 3, decision.** The chosen arm continues only if, on both held-out inputs and in both the
  default and the JCC-32B build, the paired ratio of `record + emit` cycles has its 95% interval
  below 1 and a median of at most 0.97. Anything less is a STOP for this mechanism on the VM.
- **Exactness.** Output bytes equal the shipped arm's and libbzip2's; damaged input gives the same
  error.
- **Budget.** This session, local VM only, no workstation run without a separate reviewed recipe.

## 3. Predictions

- P1: shipped waste 24 to 30% on training blocks.
- P2: the best arm brings it to 10 to 14%.
- P3: `record` falls 5 to 10% at the best arm, `emit` rises 1 to 3%.
- P4: the whole call moves by less than 1.5%, below what the VM can resolve by wall time.

## 4. Result: STOP on training, no arm chosen

4-vCPU VM (2 MiB L2), Rust 1.99.1, default build, one pinned worker, the direct route of
`decode_parallel` called with one worker. `W - 1` is waste as defined above. Cycles are per visit,
the sum over blocks of each block's least time, taken over five interleaved rounds of five calls.

**Counts (exact).**

| input | visits | 96 (shipped) | 144 | 192 | 288 | 384 |
|---|--:|--:|--:|--:|--:|--:|
| training | 13,101,002 | 26.8% | 19.8% | 15.2% | 12.7% | 12.3% |
| held-out windows | 13,401,467 | 28.3% | | 15.8% | 13.1% | |
| distinct `c07` | 24,083,123 | 28.7% | | 14.4% | 10.8% | |

The model in section 1 said 27.6% for the shipped arm. A quantum of 16 gives 26.1% (96), 13.8%
(192) and 9.5% (384).

**Cost (training).** `close` is a cheaper segment end tried after the first rounds showed the
anchor price: vector search for the sentinel, no 64-bit divide, whole-quantum copy.

| arm | record, cycles/visit | emit, cycles/visit | record ratio | record + emit ratio |
|---|--:|--:|--:|--:|
| 96 | 2.852 | 10.143 | 1 | 1 |
| 96 again (noise) | 2.881 | 10.074 | 1.010 | 1.005 |
| 192 | 2.877 | 10.385 | 1.009 | 1.018 |
| 288 | 3.066 | 10.606 | 1.075 | 1.053 |
| 384 | 3.235 | 10.605 | 1.134 | 1.062 |
| 96 close | 2.751 | 10.294 | 0.964 | 1.001 |
| 144 close | 2.720 | 10.251 | 0.953 | 0.995 |
| 192 close | 2.760 | 10.266 | 0.967 | 0.999 |
| 288 close | 2.852 | 9.529 | 1.000 | 0.954 (emit only, see below) |
| 384 close | 3.023 | 9.566 | 1.060 | 0.966 (emit only) |

The two `emit only` cells come from faster spelling in builds whose spelling source is unchanged and
which have more boundaries to pay. They did not repeat on the held-out inputs (emit 0.996 and 1.030
for 288), so they are layout or noise, not this mechanism.

**Why it fails.**

- An extra anchor costs about 270 cycles in `record` (about 220 with `close`), fitted from 96
  against 384 after crediting the removed lane-steps in proportion. A block of 110,000 visits
  spends about 310,000 cycles there, so going to 288 costs about 52,000 cycles of anchors to
  save about 35,000 of chase.
- Emission does not get cheaper: 192 and 288 plain arms spell 2 to 5% slower.
- The bar cannot be reached even with free anchors. `record` is 22% of `record + emit` here and the
  chase is 26% of the same sum in the i9's 0.5.33 stage counters. The largest cut in rounds on this
  path (1.268 to 1.123 at 384) is 11%, so 2.5% here and 3.0% there, before any anchor is paid.
  On the whole fresh call that is at most 1.3%.

**Held-out inputs, read once, descriptive only (three rounds).** `record + emit`, least: 192 close
1.019 and 288 close 1.004 on the windows; 0.988 and 1.013 on `c07`. The control against itself read
0.994 and 1.024. `record` alone on `c07` read 0.934 and 0.973: distinct blocks are longer, so an
anchor is spread over more visits, but the whole still does not move.

**Predictions.** P1 held (26.8%). P2 held (12 to 15%, and 9.5% with a short quantum). P3 missed:
`record` did not fall with plain anchors, and by at most 5% with `close`. P4 held.

**Deviations.** The arms went beyond the frozen list (`close`, `N = 144` with it). The first paired
screen (`results/train-default.tsv`) compared whole processes; its control read 0.83 to 1.05 of
itself, so the block minima above replaced it. The aligned build was not run, because the rule
needed both builds and the default one had already failed.

**Exactness.** Every arm's output CRC equals `bzip2 -dc`'s on all three inputs (`a6dd230a`,
`25d786ef`, `07a2f41b`). Damaged input was not tested: no arm went forward.

## 5. What this leaves

- **For pricing.** The shipped chase takes 1.27 to 1.29 lane-steps a visit. Going from 8 to 12
  lanes at a fixed 96 segments raised the model's waste from 16% to 28%, so a wider chase must be
  priced with its drain, `L (H_L - 1) / N`.
- **Not settled.** On the i9 a round waits on L3 rather than on instructions, so an idle round costs
  more there relative to an anchor. The 1.3% ceiling already grants that in full.
- **Reopen** only with something that fills idle lanes without new segments, or if the chase grows
  to a much larger share of the call.

## 6. Reproduce

    python3 overlay.py DEST REV N Q [close]      # copies the crate at REV and sets the arm
    cargo build --release --example drain        # in DEST, with its own --target-dir
    python3 least.py ROUNDS REPS FILE BIN_DIR n96q32 n192q32 ...

`BIN_DIR/<arm>` is that arm's target directory. Inputs: `examples/windows.rs` on the
`bench-data` windows, `w00` to `w05` joined for training and the rest for held-out (joined, the two
give the corpus SHA-256 in `bench/wikidata.json`), and on the first 11,000,000 bytes of `c07`
(122 whole blocks; the frozen text said 150).
