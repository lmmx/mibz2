# Forward fibrewise evaluation on real blocks: every excursion's RLE1 and CRC summary in the wavefront's passes

- **Investigation:** `grothendieckian-synthesis--forward-fibre-summaries`
- **Mechanism:** `forward-fibre-excursion-summary`
- **Frozen protocol base:** `origin/master` `92fc689e33` (8 December 2026). Written and pushed before any checker code ran. The only thing run beforehand was the existing column preparation (`assembly_open_prepare.py` and the census's `prep.cpp`), which reported its block counts (431 CRC-checked blocks, 233 admitted: 117 train, 116 held-out).
- **Draws on (provenance only):** `research/synthesis/clock-fibre-wavefront/` (#2845), `research/synthesis/cut-cocycle-decoder/` (#2774), `docs/journal/2026-12-08-forward-fibre-evaluation/` (#2854), all at `92fc689e33`.

---

## Frozen pre-data protocol

### 1. Question

The forward-fibre journal note proved, at row level with the free monoid, that evaluating
**prefixes forward** through the clock-fibre wavefront needs one monoid value per sub-piece:
a forward sub-piece has a constant letter history, so `P' = h(c) · P` carries the exact
text-forward prefix for all its rows, and when a sub-piece's image re-enters the base the value
is the complete excursion value for its consecutive base rows. Its first next step:

> On real held-out blocks, run the wavefront with #2774's summary as payload. Count
> compositions, check every excursion's summary against a direct walk, and price the pass on the
> development host against #2845's budget (about 8.2 ns per piece to keep the interval-cut
> saving).

This investigation does exactly that for the census's chosen base `fixed:GF:1:4` (B1), and closes
the loop the note only described: glue the excursion summaries in text order and check the
block's decoded length and bzip2 block CRC against the real block.

Form (b), a bridge, with its exactness established and its pass priced on the development host.
No decoder change, no workstation run.

### 2. Material (exact paths at the base above)

- `research/synthesis/clock-fibre-wavefront/checker/fibres.cpp`: the bundle wavefront (section 3
  of that record). Its construction is reproduced, with a payload added, and checked against the
  same reference.
- `research/synthesis/interval-cut-position-census/checker/cut_census.cpp`, **included by path
  and unmodified**: `from_bytes`, `induce`, `read_L`, `bucket_grid`.
- `research/synthesis/cut-cocycle-decoder/README.md` and `cutglue.py`: the RLE1 automaton with
  eager emission (states `I` and `(c, k)`, `k = 1..4`), the five entering cases relative to a
  word's first byte, the pending-byte substitution, and the affine CRC glue.
- Corpus and columns exactly as the census and the clock-fibre record: `bench-data`
  `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, `windows/wikidata-20261019`, corpus SHA-256
  `82f65ace…9915`. The **116 held-out blocks** decide. The decoded output of each block
  (`assembly_open_prepare.py`'s `.block`, after its 4-byte primary) and the CRC stored in its
  single-block stream (`.coded`) are the end-to-end references.

### 3. The payload (frozen)

A summary of a nonempty pre-RLE1 word `w` with first byte `b` holds, for each of the five
entering cases `j = 0..4` of #2774 (representatives `I`, `(b,1)`, `(b,2)`, `(b,3)`, and a
pending `(p, 4)`):

- the exit state;
- the decoded length `len_j` (eager emission);
- the zero-seeded CRC register `crc_j` of the decoded bytes and `x^(8 len_j) mod P`
  (bzip2's polynomial `0x04C11DB7`, MSB first).

For case 4 the first `b` decoded bytes are copies of the unknown pending byte `p`. The payload
stores the register and shift of the rest `Y` (the pending-byte substitution), so the true
register is `R(p^b) · x^(8|Y|) xor R(Y)`, one table lookup and one carry-less multiply.

This is the five-case presentation of #2774's monoid `M`, extended by the CRC that #2774 left
out of its normal form. It is not the two-counter normal form: that form is the minimal
presentation of state and length, and the five-case one is a faithful, redundant presentation
that composes in constant work too. Section 1 of #2774 says the five lengths are two counters
plus bounded corrections; the check below asserts that identity on every payload as well.

`h(c)` is the summary of the one-byte word `c`. Prepending `c` to a summary `P` (`P' = h(c) · P`)
is a constant-work rule. Cases `0..3` of `c·w` read `c` (one byte written) and enter `w` in the
case that state is for `w`'s first byte. Case 4 writes `c` copies of the pending byte and enters
`w` idle.

### 4. Construction (frozen)

The bundle wavefront of the clock-fibre record over `B = [l, h)`, with one payload per piece:

- floor 0: for each letter `c` of the `B`-rows, the interval `J_c` carries `h(c)`;
- each exterior piece is split at run boundaries; a sub-piece with letter `c` and payload `P`
  maps by `LF` to its image with payload `h(c) · P`; the images are collected per letter in floor
  order, concatenated in increasing letter and cut at `l` and `h`; the pieces of one image share
  its payload (an index, not a copy);
- pieces inside `B` exit with their payload. A group's payload is the summary of the return word,
  in text-forward order, of every base row in it.

A **composition** is one `h(c) · P`: one per sub-piece plus one `h(c)` per letter of `B`.

**Glue.** Let `p` be the block's primary row. Walk `LF` from `p` to the first row `q` in `B`
(`k >= 0` steps): these letters are the text's last `k` bytes. Let `b0` be the base row whose
excursion exits at `q`. Walk `LF` from `b0` to `p`: these letters are the text's first bytes.
These two walks are one excursion split at the text origin and are evaluated directly. In text
order, the text is that prefix, then the excursion words of the base rows reached by following
the inverse of the induced map from `b0` until the start `q`, then that suffix. The glue carries
the actual RLE1 state (classifying it against each word's first byte), the decoded length and
the CRC register, starting from `I` and `0xFFFFFFFF`. It takes `|B|` steps.

### 5. Checks (frozen)

- **C1 (small cases).** Every binary column up to `n = 9` and ternary column up to `n = 6` with
  every interval, plus 2,000 seeded random run-structured byte columns up to `n = 3,000` with
  random intervals. The groups equal `induce`'s residual (as in the clock-fibre comparison).
  **Every base row's** payload equals the summary computed directly from the word got by walking
  `LF` from that row back to `B` (all five cases, every field). The glue over the mark's cycle
  equals the eager decode of that cycle's text (final state, length, CRC register). Zero
  mismatches required. Small alphabets are mapped to bytes `{0, 1, 2}` and to `{0, 4, 255}`, so
  RLE1 runs and counts of every size occur.
- **C2 (held-out exactness).** On all 116 held-out blocks, base B1: the groups equal `induce`'s
  residual; every base row's payload equals the direct summary of its walked return word; the
  glue gives the block's decoded length, the CRC of the decoded `.block` bytes and the CRC stored
  in the block's stream, and ends in a non-pending state. Guards: wavefront pieces `W` =
  6,707,182 and sub-pieces 8,244,961, exactly the clock-fibre record's held-out figures. A
  difference voids the census until explained.
- **C3 (counts).** Per block: `|B|`, groups, `W`, sub-pieces, compositions, exterior rows,
  passes, directly walked letters in the glue, and the decoded bytes whose summaries the payloads
  carry.

### 6. Pricing (frozen; development host)

A lean copy of the construction (no checks or line accounting) in three variants, sharing code:

- `plain`: the wavefront alone (splits, stable partition, cuts, exits);
- `rle`: plus the payload's exit states and lengths;
- `full`: plus the CRC registers and shifts (the payload of section 3).

Each variant's output is compared with the checked construction before timing. Per block, each
variant runs 7 times, interleaved, single-threaded, and the minimum is kept. Not charged: the
per-row `sym`, `LF` and run-end arrays (Open's run pass has their information; this is
optimistic for every variant alike), the glue (|B| steps, reported separately).

`t_v` is the sum over held-out blocks of variant `v`'s per-block minimum, and `W` the held-out
piece count. Two verdicts, applied once:

- **A, the summaries' own price**, `I = (t_full − t_plain) / W`:
  **CHEAP** if `I <= 2.0` ns per piece (a quarter of the 8.2 ns budget); **COSTLY** if
  `I >= 8.2` ns; **MARGINAL** otherwise.
- **B, the whole pass**, `t_full / W` against the 8.2 ns per piece budget of
  `research/synthesis/interval-cut-consumer-i9/` (taken there per strip visit; the wavefront visits
  0.756 of the strip visits, so per piece is the stricter reading here):
  **WITHIN** if `<= 8.2` ns; **OVER** if `> 16.4` ns; **MARGINAL** otherwise.

The development host is slower than the i9 that set the budget, so verdict B is conservative in
the direction of OVER. Verdict B about `plain` alone is reported as information for the open idea
claim `interval-cut-wavefront-builder`, whose frozen protocol (a Rust arm inside
`construction::set_substitute`, exact against the residual table) this does not replace.

### 7. Budget

One session. Checker in C++17 (standard library and the `pclmul` intrinsic), single-threaded,
under 30 minutes for C1, C2 and pricing together. At most one repair of the checker for a bug
found by C1 or C2 before the census is read; the frozen rules are not changed after data.

---

## Results

Reproduce with `sh checker/run.sh WINDOWS_DIR WORK_DIR` (about 2 minutes). `data/c1.txt` and the
two census files regenerate byte for byte (`data/SHA256SUMS`); `data/price-heldout.tsv` is a
timing on this host (`data/env.txt`).

### Checker repair (the one allowed), before the census was read

The first C1 run found 126,628 glue mismatches out of 654,039 glues, and no payload or group
mismatch. Cause: when the primary lies in `B` and its cycle has a single base row, the glue loop
started and stopped at the same row and glued nothing. The repair glues the excursions starting
at `p` with a do-while when `p` is in `B`. C1 then passed in full; the census ran after it.

### C1 (small cases): PASS

`data/c1.txt`: 117,684 cases (115,684 exhaustive over the two byte mappings, 2,000 random byte
columns), every group equal to `induce`'s residual, and the lean variant equal to the checked one.
**1,351,057 base rows, every payload equal to the direct summary of its walked return word**, in
all five cases and every field, and the two-counter identity of #2774 holds on every one.
654,039 glues (285,388 with the primary outside the base, 20,759 ending pending) equal the eager
decode of the cycle's text. 200,000 carry-less products agree with the bitwise reference.
**0 mismatches.**

### C2 (held-out exactness): PASS on 116 of 116 blocks

| held-out, B1 `fixed:GF:1:4` | |
|---|---:|
| groups (= clock-fibre record) | 1,546,491 |
| wavefront pieces `W` (guard 6,707,182) | **6,707,182** |
| sub-pieces (guard 8,244,961) | **8,244,961** |
| compositions (`h(c)·P` per sub-piece, plus 8,712 letter units) | 8,253,673 (1.231 per piece, about 71,200 a block) |
| exterior rows carried | 78,907,734 |
| passes per block, mean (max) | 129.5 (227) |
| base rows checked against a direct walk; mismatches | 25,491,111; **0** |
| two-counter identity failures | 0 |
| glue: decoded bytes = `.block` length; CRC = CRC of `.block` = CRC stored in the stream | **116 / 116** (104,396,034 bytes) |
| glue steps; letters walked directly for the straddling excursion | 25,491,199; 728 |

Training (information only, `data/census-train.tsv`): 117 of 117 blocks pass every check.

So the forward fibre evaluation is exact on real blocks with a nontrivial monoid. One payload per
sub-piece, composed in constant work, carries every excursion's RLE1 exit state and decoded length
for each of the five entering cases, and its CRC contribution. Glued in text order, those
summaries reproduce each block's decoded length and bzip2 CRC without decoding a byte of it,
apart from the one excursion split at the origin.

### Section 6 pricing (development host, held-out)

| variant | ns per piece (aggregate) | ns per piece, per-block median (range) | µs per block, median |
|---|---:|---:|---:|
| `plain` (wavefront alone) | **15.36** | 14.45 (12.21–24.54) | 729 |
| `rle` (+ states and lengths) | **17.60** | 15.04 (13.18–37.61) | — |
| `full` (+ CRC registers) | **35.65** | 29.96 (25.53–91.46) | 1,473 |

The aggregates are from the first pricing run, which decides. Its file was overwritten by a second
run of the same binary plus a diagnostic timing of the glue chain (below). That second run gives
14.98, 16.77 and 34.55 ns per piece, `I` = 19.56, with the same verdicts. The per-block columns
come from the second run.

**Frozen verdicts (section 6, applied once):**

- **A, the summaries' own price: COSTLY.** `I = (t_full − t_plain) / W` = **20.29 ns per piece**,
  at least 8.2.
- **B, the whole pass: OVER.** `t_full / W` = **35.65 ns per piece**, more than 16.4.

Information, not verdicts:

- The **RLE1 state-and-length part rides almost free**: `rle − plain` = 2.24 ns per piece (1.78
  in the second run), against the 2.0 ns threshold that verdict A applied to the full payload.
  It is 1.8 ns per composition. The cost is in the **CRC**: about 18 ns per piece, from three to
  five carry-less products per composition and a 44-byte register block per payload.
- The plain wavefront alone, 15.36 ns per piece on this host, would fall in verdict B's MARGINAL
  band. It is a first development-host figure for the idea claim `interval-cut-wavefront-builder`,
  with per-row `LF` and run-end arrays uncharged. It is not that claim's frozen gate.

### The glue is a walk over the base (diagnostic)

The journal note expected "a CRC fold over excursion summaries then checks the block in |B|
steps". It does, but for this base `|B|` is not small. B1 holds about 24% of the rows: 25,491,111
held-out base rows, 3.8 glue steps per wavefront piece and **1.88 times Open's 13.53M visits on
the same blocks**. Each step depends on the previous one (the next base row in text order is the
inverse of the induced map). Timed alone, with the inverse array built untimed, the chain costs
**11.1 ns per base row, about 2.5 ms a block** (median), more than the wavefront itself. The
whole glue as written, which also builds the inverse by binary search over groups, costs
105 ns per piece.

Row by row, the glue is the induced system's walk at row level. The census's residual `D` keeps
about 32,600 rows a block (`V(B)`), so the economical glue is Open's own induction on `D`
with `M`-valued labels in place of bytes, which #2774 section 6 says gives the same product.
That is not built or priced here.

## What this changes in the programme's picture

- **Forward fibre evaluation is exact on real data with the decoder's own monoid.** The
  free-monoid check of the journal note extends to `M` (five-case RLE1 states and lengths with
  CRC) on all 233 blocks: 25.5M held-out excursion summaries, each equal to a direct walk, and
  116/116 block CRCs from summaries alone. Shared past, one payload: 1.23 compositions per
  wavefront piece.
- **What rides cheaply is state and length.** About 2 ns per piece buys every excursion's RLE1
  exit state and decoded length in every entering case, which is what output offsets and entering
  states need. The CRC in register form costs about eight times as much. A CRC is better computed
  by whoever writes the bytes, or carried in a presentation that uses the tracks' merging (at most
  two distinct tails after #2774's synchronisation point), which this record does not build.
- **Offsets are not yet cheap.** Turning summaries into offsets and entering states needs the
  text order of the base, and at row level that is a dependent walk of `|B|` steps, 1.9 times
  Open's visits for B1. The open question moves to the residual: can the prefix over `M` be taken
  along Open's induction on `D`, about 32,600 kept rows a block, instead of along base rows?

## Handoff (exact)

- Journal next step 1 is done (this record). Step 3 (summaries-first emission on an i9 cell) is
  **not earned** in this form. CRC riding is COSTLY. The state-and-length payload is cheap, but
  its glue at row level costs more than the pass.
- The justified next question is the glue over `D`: label the residual's tokens by their
  groups' `M`-summaries (`rle` payload only) and take the prefix product along Open's induction
  on `D`, priced against the 2.5 ms row-level chain and against Open's construction on `D`. It
  draws on `research/synthesis/interval-cut-emitter-consumer/` (the consumer of `D`) and #2774
  section 6.
- Journal next step 2 (the composition law written formally, and the question to word-algebra
  and species-calculus) is untouched.

No decoder, queue or `src/` change was made.
