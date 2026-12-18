# Three disagreements between the two 18 December screens, settled

*18 December 2026. Claim `reconcile-screens`. Research only: no decoder change. The predictions
were frozen in [FROZEN.md](../../research/explorations/reconcile-screens/FROZEN.md) (`c12abef6`)
before anything was measured. The scripts and raw tables are in
[research/explorations/reconcile-screens/](../../research/explorations/reconcile-screens/README.md).*

Two sessions screened decoder ideas against the same recorded walks on 18 December. One is Neon,
in two rounds: [round 1](2026-12-18-neon-projected-ideas.md) and
[round 2](2026-12-18-neon-projected-ideas-round2.md). The other is
[#3661](2026-12-18-projected-ideas/README.md). On three questions they reported opposite
figures, and later claims take those figures as premises. Each question was rerun here with both
sessions' methods side by side at one pin:
- the decoder at master `e1f06c29`;
- the walk recordings at `9a5bb2f5`;
- the Wikidata corpus, SHA-256 `82f65ace…`, 431 blocks;
- one pinned thread of the research VM.

Neon's probe code is not on master, so its arms were rebuilt from its journal's description.
The two journals' frozen verdicts are not edited. This note supersedes their figures by citation.

## 1. Counting a pattern by backward search: neither 2.98× nor 0.863

Backward search counts a pattern's occurrences from the block's BWT string. It needs no
construction, walk or spelling. Neon reported that "scan + `runs::front`" took 185.6 ms against
553.7 ms for a full decode, "2.98× faster". #3661 froze a rule before measuring: keep the idea if
counting costs at most half of decoding. It measured 0.863 and killed the idea.

**The two numerators measured different representations.** Neither of the cheaper choices is
mentioned in #3661's write-up.
- **#3661's route** materialises the whole last column with `mtf::mtf`. It then builds a
  full-length bit vector for every distinct byte of its four patterns, twelve vectors a block.
- **Neon's route** stops at `runs::front`, which produces the run records that Open's
  construction reads anyway. It then counts from a small table of checkpoints taken over those
  records, for one query's bytes only.

At this pin, minima of five, all 431 blocks, the default build (the 32-byte-aligned build within
4%):

| Stage | ms | × `decode_block` | Instructions per output byte |
|---|--:|--:|--:|
| `mtf::mtf` (the whole column) | 133.9 | 0.402 | 4.02 |
| twelve full-length bit vectors | 191.2 | 0.574 | 2.35 for one query's three bytes |
| `runs::front` (run records) | 48.8 | 0.146 | 2.14 |
| one query's checkpoints, every 64 records | 22.5–54.8 | 0.07–0.16 | 1.33 for `"Q5"` |
| the search itself | 0.06–0.33 | <0.001 | |
| `decode_block` (OpenCells, output cleared) | 333.3 | 1 | 12.62 |

The reconstruction matches Neon's description. Its tables are 1–69 KiB (Neon: 17–38 KiB). It
scans 54–429 records a block (Neon: 181–935 steps). Building a query's checkpoints over the whole
file costs 23–55 ms (Neon: 54–69 ms "standalone").

**The like-for-like figure for one query is 0.21–0.31 of `decode_block`.** That is front,
checkpoints and search, with the scan excluded from both sides as #3661's frozen contract
specified. By query: `"Q5"` 0.272, `enwiki` 0.246, `"P31"` 0.304, `\n` 0.214, `"Q42"` 0.311.
Instruction counts agree at 0.275 for `"Q5"`. With the shared scan charged to both sides it is
0.36–0.44, which is 2.3–2.8× faster than decoding.

**Which figure was wrong.**
- **#3661's 0.863** (0.977 here) correctly prices its own route. But the route spends 0.40 of a
  decode building a column that counting does not need, and 0.57 on bit vectors that sampled
  checkpoints replace. Its kill applies to that implementation, not to backward search.
- **Neon's 2.98×** has a numerator without the checkpoints or the search, which its journal
  priced separately. Its denominator best matches a whole-file decode into one growing output,
  timed as a single run or median. Here the median of `mibz2::decode` is 504 ms, and of
  `decode_block` appending into one buffer 535 ms; both are within 10% of 553.7 ms. The minimum
  of five per-block decodes into a cleared buffer is 357–406 ms, and that leaner denominator
  removes about a fifth of the gap. Neon's 185.6 ms for scan plus `runs::front` could not be
  reproduced: here it is 98–135 ms. Its harness is not on master, so the cause is unknown.

**#3661's four-pattern contract still misses its bar on the same representation, if the tables
are built separately.** Front, four separate checkpoint tables and four searches sum to 199 ms,
0.597 of a decode. One table over the union of the four alphabets would cost less. That was not
frozen and was not measured.

**Exactness.** The two routes agree on every block and pattern. Against the decoded output, all
five patterns are exact except `\n`: 15,730 counted against 15,619 present, on 37 blocks. The 111
extra are RLE1 count bytes equal to `0x0A`, as #3661 found. Neither route is exact in general.
Neon's "exact" held only for the queries it used.

## 2. Two walks on one core: the projector could not show the gain

Neon (A9) projected two blocks interleaved in chunks of 64 and 512 records at +1.1%. #3661 (a6)
projected −22.6% over 116 pairs, and killed the idea anyway because it is about 5–6% of a decode.

**The two arms are not the same computation.** In Neon's command,
`projectors latency --cores 1 --interleave Q A B`, the interleave applies only inside the cache
simulation. The latency projector then replays each block's log on its own, so the two walks'
dependence chains never share the replay's load window. Read from the projector's source, its
arm can show interference and cannot show overlap. #3661's `xform zip` merges the two logs into
one, a record of each in turn, so its one replay sees sixteen chains.

On blocks 85 and 87, i9 model, warm, the two blocks walked in turn take 565.2 µs with the stream
prefetcher and 609.8 µs without:

| Arm | Q = 1 | 8 | 64 | 512 | 4096 |
|---|--:|--:|--:|--:|--:|
| merged log (#3661's `zip`, Q records of each in turn), stream prefetch | **0.783** | 0.797 | 0.998 | 1.101 | 1.110 |
| the same, no prefetch | 0.789 | 0.803 | 0.992 | 1.097 | 1.109 |
| per-log replay (Neon's `--interleave`), stream prefetch | 1.123 | | 1.123 | 1.112 | |
| the same, no prefetch | 1.106 | | 1.106 | 1.106 | |

- **#3661's figure reproduces.** This pair has 0.7886 in its table and 0.783 here.
- **Neon's arm gives +10.6% at every quantum, including Q = 1**, as its wiring implies. Its
  baseline reproduces (304.9 µs a block, Neon's 304.8), but its interleaved 308.1 µs does not
  (337.2 here). The projector's cache and latency code has not changed since Neon's commit, so
  the difference lies in Neon's recordings or command, which are not on master.
- **Neon's quanta are too coarse even in a merged log.** At Q = 64 the gain is gone (0.99–1.00).
  At Q = 512 a merged replay costs +10%, the interference that Neon's arm measured.

**Neither baseline was wrong; the two arms answer different questions.** Neon priced switching
between two blocks every 64–512 records, which loses about 10% to cache interference. #3661
priced a fused loop that issues both blocks' loads within one window, which gains 22% of the
walk. Both kills stand: the gain is about 5–6% of a decode, under the 8.5% floor. Neon's A6, a
single block walked with 16 lanes at −22%, gets the same sixteen-chain overlap without doubling
the footprint.

## 3. Settlement and CRC: about the whole residual, not half

The latency projector misses a fixed cost per full Open block. Measured walk time is 2.49 ns a
row plus 71 µs; the prediction is plus 6 µs, so about 65 µs is missed
([research/distillate step 4](../../research/distillate/README.md)). Settlement filters each
block's output for RLE1 runs and checks its CRC. Neon priced it at 0.075 ns a byte. #3661 quoted
36.5 µs a block and concluded that the fixed cost is "about half settlement".

**36.5 µs is the mean over all 431 blocks.** 197 of them hold under 1,000 bytes and settle in
0.07 µs. The rerun at this pin, default build:

| µs a block | All 431, mean | 234 full blocks, mean | Full, median |
|---|--:|--:|--:|
| settlement (filter + CRC, timed per 8 KiB piece, #3661's method) | 37.2 | 68.5 | 68.4 |
| the same, timed in one interval a block | 36.5 | 67.2 | 66.9 |
| CRC alone | 25.5 | 46.9 | 47.2 |

- **0.075 ns a byte** (0.0765 here) is total settlement time over total bytes: 69 µs for a
  900,000-byte block.
- **The per-piece timer does not explain the gap.** It adds 1.3 µs a block (a timer pair costs
  26 ns).
- **Settlement is about 105% of the 65 µs residual**, and CRC alone 65–72%. #3661's "half"
  compared an all-block mean with a full-block residual.

The share is stated in time. The projector's prediction was `max(t_mem, t_ins)`, so settlement's
instructions can hide under the memory term. The first run of the 32-byte-aligned build measured
104 µs. Two repeats of both builds gave 68.1–69.5 µs, so that run was VM noise.

## Predictions against the frozen rule

| | Frozen | Result |
|---|---|---|
| P1a | scan + front within 10% of scan + `mtf` | **failed**: front costs 0.36× `mtf` |
| P1b | 553.7 ms is a whole-file decode at a median, 1.3–1.7× the minimum per block | **partly held**: two such candidates lie within 10%, at 1.24–1.32× |
| P1c | one query, scan excluded: 0.40–0.70 | **failed low**: 0.21–0.31 (0.36–0.44 with the scan) |
| P1d | the counts agree; they differ from the output only by RLE1 | held |
| P2a | Neon's arm reproduces about +1% | **failed**: +10.6–12.3% |
| P2b | #3661's zip/cat on 85+87 is 0.73–0.86 | held: 0.783 |
| P2c | Q = 64 keeps under half the gain; Q = 512 is 0.95–1.02 | Q = 64 held (no gain left); Q = 512 failed (1.10) |
| P2d | under the floor as a share of a decode | held (#3661's 5–6%) |
| P3a–c | 55–72 µs a full block; timer under 10%; 85–110% of the residual | held: 68.5 µs, −1.9%, about 105% |

## What it changes

- **Backward-search counting is not dead.** On run records with sampled checkpoints for one
  query it counts at 0.21–0.31 of a decode, with exact agreement between the two routes. For a
  query-at-a-time deliverable it is the cheapest exact route measured on the VM. The i9 rule in
  Neon's C3 is the next test (≥ 2.5× `BzReader::parallel_slice` + `memmem`).
- **Interleaving blocks on one core stays killed.** The overlap it needs is the wide-lane
  chase's, at half the footprint.
- **Any settle fusion starts from about 68 µs a full block**, about the whole residual, not from
  36.5.
