# INV1 format: covered by climb instance w

Status: COMPLETE for climb instance a (principal redirect, 2026-12-24). Verdict: STOP here as a duplicate; no further invention or pricing belongs in this file. The format cell is run early, with the first cells' results, by climb instance w as task feed-w-format: synth/C/w-feed-w-format.md and its --k--check.md files (ranking synth/RANK-w.md, pool synth/pool-w.jsonl). An instance-a inventor reaching this file returns one candidate with verdict stop, key cell-format-covered-by-w, and this path as its witness.

## Instance-a inventor record (2026-12-24, at local HEAD 8d44ce5ecb)

The instance-a cell-format inventor reached this file and returns one candidate: verdict stop, key
`cell-format-covered-by-w`, this file as its witness. It adds no invention or pricing of its own. The climb
skips the checker for inventor STOPs, and w's cell STOP (`fmt-cell-bound`, candidate 1 of feed-w-format) has
had no independent check. This record therefore re-runs the cover's witness, recounts its counts with
separate code, and audits the STOP's list of the format's free information for omissions. w's two sub-bar
pieces, `fmt-injective-cert` and `fmt-quartet-mask`, have their own checks and are not repeated here; their
verdicts are folded in below.

Units are x1 CPU ms over the 233 Open blocks, route 10t_direct, release 0.5.35 (pin 10ffe9de12b6), bar 10.58.
Every number below is a count or a recomputation from cited prices; none is a wall time.

### Cover

w's `fmt-cell-bound` ([../C/w-feed-w-format.md](../C/w-feed-w-format.md), commits bc8a8b1518 and 4c6e16a915)
claims that no exact body using the format's free information inside the shipped direct route saves 10.58 ms
x1 on Wikidata x4. Its pieces and their charged ceilings:

| piece | ceiling | realistic | owner or prior STOP |
|---|---:|---:|---|
| injective certificate (records re-check) | 1.25 | 0.9 | w `fmt-injective-cert` |
| 256-entry loops over absent bytes | 0.4 | 0.1 | below 0.1% |
| CRC fold, measured / stage basis | 5.67 / 9.40 | 0 | L272 |
| RLE1, unowned (edited_length + seal metadata - floor) | 8.28 | 1.5-3 | w `fmt-quartet-mask` |
| block-end chaining | 2.57 | ~0 | INV1/huffman C-huff-2 |
| RLE1 pooled with owned pieces (aa wiring premium, ret_start) | 15.19 | - | W00 seed-words pick 3; #3940 hold |

Both sub-bar pieces have since been checked, and both checks end in STOP:

- **`fmt-injective-cert`** ([../C/w-feed-w-format--2--check.md](../C/w-feed-w-format--2--check.md), commit
  bf3172a495). The body is exact, with a ceiling of 1.51 and a realistic saving of 1.04 on master. It is PR
  #3925's M2, which sits inside the #3940 hold's composition, so its saving there is 0.
- **`fmt-quartet-mask`** ([../C/w-feed-w-format--3--check.md](../C/w-feed-w-format--3--check.md), commit
  1b046c3541). The check refutes the body as stated: LONG dedup hits lose their expansions. Repaired, its ceiling
  is 3.83 and its realistic saving 0.84-1.44.

### Rerun 1: w's scripts, unchanged

`fmt_invariants.py`, `fmt_bound.py` and `fmt_cg_lines.py` were copied unchanged into a scratch mirror. Their
sha256 values (a48eb3a5..., b01dd8c8..., e5929a7f...) are the ones w recorded. The mirror links the captures
and reads the three shared callgrind outputs `/home/user/scratch/pic/calib/cg-b{1,51,379}.out`.

- The runs take 1.8 s and 2.5 s.
- They reproduce the committed `../C/scripts/out/fmt_invariants.json` (sha256 a51ecc0f...) and
  `out/fmt_bound.json` (9061b70a...) byte for byte (`cmp`).

### Rerun 2: an independent recount with separate code

`python3 research/explorations/paid-inversion-climb/synth/C/scripts/fmt_dup_check.py` (sha256 97745ab7...,
about 7 s) writes `../C/scripts/out/fmt_dup_check.json` (sha256 d89a7cd7...). The output is deterministic: two
runs compare equal with `cmp`. The script imports nothing from w's scripts and reaches each fact by a different
route.

- **A. Format front from the symbols, not from L.** It decodes the captured MTF/RLE2 symbols: RUNA and RUNB in
  bijective base 2, MTF over the used bytes in increasing order, and EOB = nInUse + 1. EOB occurs once, as
  the last symbol, on 16/16.
  - The decode reproduces L exactly on 16/16 blocks, so the increasing `seq_to_unseq` is the right initial list.
  - No literal ever repeats the byte before it (0 merges), so runs alternate bytes.
  - The records split at 127 are injective on 16/16. That is the premise of `fmt-injective-cert`, here on
    the decoded stream.
  - Records: x1 726,150, dev 1,005,152.
- **B. RLE1 by a port of libbzip2 1.0.8 `unRLE_obuf_to_output_FAST`.** The port is non-randomised and keeps
  the end test on the fetch count (save_nblock + 1 fetches). w used an automaton over maximal runs instead. The
  block CRC comes from a separate MSB-first CRC-32 with a 16-bit table (check value of "123456789" =
  0xFC891918); w used zlib with bit reversal.
  - The output length equals the captured out_bytes, and the CRC equals the header CRC, on 16/16.
  - RLE1 runs: x1 194, dev 432. Output minus input bytes: +37 and +167.
  - Count bytes equal to their letter: 0.
  - Runs a block: 6 to 94 on the captures (x1: 1 to 1,234 over all 233 blocks, map/code.md 5.10). No block
    lacks a run, so no block-level skip certificate exists.
- **C. Quartet contexts by FM backward search on the cyclic BWT.** |J(a,k)| comes from rank by binary search
  over each byte's occurrence list in L. w counted k-runs in T instead.

  | | J2 | J3 | J4 |
  |---|---:|---:|---:|
  | x1 | 123,638 | 7,511 | 194 |
  | dev | 118,632 | 9,316 | 432 |

  - Letters with a nonempty J(a,2): 43.9 a block on x1, 47.9 on dev. With a nonempty J(a,4): 8.25 and 10.6.
  - J(a,5) is empty, and the sum of |J(a,4)| equals the RLE1 runs, on 16/16.
  - **Every count in A, B and C equals w's on all 16 blocks.**
- **D. The ceilings, recomputed from the constants w cites:**
  - injective certificate 1.254;
  - CRC 5.666 (measured basis) and 9.401 (stage basis), against a floor of 3.351 (0.078 cycles/B) and an emit
    fold of 9.017;
  - RLE1 unowned 8.282;
  - RLE1 pooled 15.186.

  The largest single-body ceiling in the cell is therefore the CRC fold at the stage price, 9.401. It is
  1.179 below the bar, and its realistic saving is 0 by L272: no exact fold beats the shipped one on fresh tiles.

### Completeness audit: every element of the format against w's section 1 table

| element (bzip2 1.0.8) | what the decoder learns | w row | status |
|---|---|---|---|
| stream header `BZh` + level 1-9 | n <= level x 100,000 < 2^20 | 7 | exploited (17/18-bit chase, u16 ranks, Narrow nodes) |
| block magic 0x314159265359 | block starts | 8 | <= 2.57; C-huff-2 STOP |
| block CRC | check over the RLE1 output | 4, 4b | <= 5.67 / 9.40; L272; per-visit homomorphism negative (dead-ends 124, 127) |
| randomised bit | deprecated path | 9 | one branch a block |
| origPtr | primary row | 6 | constant a block |
| used map, 16 + 16 x 16 bits | alphabet; increasing `seq_to_unseq` | 1, 1b, 2 | 1.25 (checked 1.51; #3925's M2, held) + <= 0.4 |
| nGroups (2-6), nSelectors | per-block constants | 3, 9 | see the first extra row below |
| selectors, MTF + unary; code lengths, delta-coded 1..20 | group-to-table map; tables | 3 | INV1/huffman STOPs |
| Huffman data: RUNA, RUNB, MTF 1..nInUse-1, EOB | symbols | 2, 3 | INV1/huffman, INV1/mtf |
| RLE2: zero runs in bijective base 2; MTF over the used bytes | L and its run lengths | 1, 2 | injectivity (row 1); the front is c1's STOP (8.53) |
| BWT of cyclic rotations, one n-cycle | the inversion | 6 | the inversion cells |
| RLE1: 4 equal bytes + count 0..255 | output length; count bytes | 5 | 8.28 unowned; 15.19 only pooled with owned pieces |
| stream footer 0x177245385090 + combined CRC | stream check | 4, 8 | constant a stream |
| byte padding; concatenated streams | stream boundaries | - | nothing to skip |

Three facts are not rows in w's table. Each has no body:

- **syms <= 50 x nSelectors, and at most 20 bits a symbol.** The reference decoder fails when the selectors
  run out. The shipped loop already uses both bounds. `decode_runs_inner` (block.rs:207-248, pin 10ffe9de12)
  hoists the input-overrun test to each coalesced selector run: 125 B a 50-symbol group plus a 16 B margin. It
  returns `SelectorOverrun` when the runs are exhausted, and the 900,100-symbol reserve is virtual capacity.
  The per-symbol loop (huff.rs:735) counts symbols per batch against the run's 50 x take target and finds
  EOB on its slow path; the format adds no bound that would remove a per-symbol test. Ceiling about 0.
- **Encoder conventions are not format guarantees.** The reference encoder uses lengths <= 17, counts <= 251,
  and n = 100,000 x level - 19 for non-final blocks. Such facts could gate a fast path only with an exact
  fallback, and no shipped per-unit cost depends on them:
  - the 10-bit root LUT is the same for 17 and 20;
  - n is known once the front ends.

  Ceiling about 0.
- **The block CRC as a certificate for speculation.** A speculative body checked by the CRC is exact only if
  every speculation failure is guaranteed detectable: bursts of at most 32 bits are, wider patterns only with
  probability.
  - A mis-speculated walk, word, offset or RLE1 run on this route replaces or shifts whole words, not one
    short burst.
  - So no stage has a speculation this certificate makes exact.
  - Malformed input keeps the reference behaviour only through the exact fallback, which every such body would
    still carry.

  No body.

### Verdict

The cell STOP stands at this head for the target. The largest charged single-body ceiling in the format cell
is 9.40 ms x1 (CRC fold, stage basis, realistic 0), below the 10.58 bar. The next largest is RLE1 unowned at
8.28. Every count behind it reproduces with independent code. The audit finds no element of the format that
w's table omits with a nonzero ceiling.

Three limits bound the STOP:

1. **Pooled RLE1 (15.19) is above the bar only as a pool.** It needs two owned pieces:
   - the aa wiring premium, owned by W00 seed-words pick 3 (triaged sub-bar at about 7.6; 2.62 realistic and
     6.22 ceiling in w's composition table);
   - `ret_start`, the #3940 live hold, which must get no second producer.

   w notes (section 2.3) that pick 3's fused seal-wire still pays the shipped metadata inside its 9.3 ns a band,
   so the unowned piece composes with pick 3 rather than overlapping it. The pool is a composition of owned
   pieces, not a format body. Its realistic value is about 3.5-5.6: pick 3's 2.62, plus the checked 0.84-1.44
   of the repaired quartet mask, or up to w's 1.5-3 for the whole unowned piece.
2. **The held-out SCREEN upper of the unowned RLE1 piece is about 13.6.** That is w's own figure. It is a
   reason to measure the seal's metadata share (w's next action: time the seal with `rle_meta.enabled` forced
   off and on), not a candidate on the Wikidata x4 target.
3. **The sub-bar pieces are settled by their own checks.** Both are STOPs (above), which only lowers the
   cell's realistic total.

### Mirror commands

`$SP` is any scratch directory outside the repository.

```
INV=/home/user/mibz2/research/explorations/paid-inversion-climb
M=$SP/mirror
mkdir -p $M/synth/C/scripts/out
cp $INV/synth/C/scripts/fmt_invariants.py $INV/synth/C/scripts/fmt_bound.py $INV/synth/C/scripts/fmt_cg_lines.py $M/synth/C/scripts/
ln -s $INV/captures $M/captures
ln -s $INV/synth/tools.py $M/synth/tools.py
cd $M/synth/C/scripts
python3 fmt_invariants.py && python3 fmt_bound.py
cmp out/fmt_invariants.json $INV/synth/C/scripts/out/fmt_invariants.json
cmp out/fmt_bound.json $INV/synth/C/scripts/out/fmt_bound.json
cd /home/user/mibz2 && python3 research/explorations/paid-inversion-climb/synth/C/scripts/fmt_dup_check.py
```
