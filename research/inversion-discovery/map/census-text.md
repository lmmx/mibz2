# Map part "census-text": text-side structural census (Wikidata x1, 233 Open blocks)

Status: **COMPLETE** (2026-12-24). Build-free: Python 3.13.18 + numpy 2.5.3 on the shared captures.
Pins: work branch `claude/peaceful-hamilton-f8pwye` @ 3ed8b887 (BRIEF pins master 9792490c); captures
`research/inversion-discovery/data/wikidata/` (manifest.tsv, loader `tools/blocks.py`); hole pricer branch
`claude/exciting-shannon-0vsbqx` @ e7c6cb45 (`research/explorations/synth-operation-holes/holes.py`, worktree
`/tmp/claude-0/s/613950128668/scratchpad/holes-wt`), cost map release 0.5.35. Scripts and raw outputs:
`map/census-text/` (replay in section 7).
**ORACLES:** T, sa, lcp, isa are analysis oracles. Nothing here is a free decoder input; every number is a property of
the text and of Open's retained set. Section E's oracle rows are an explicitly CONDITIONAL allowance (parse and
phrase-end ranks free).

## 0. Decision-relevant facts

1. **z = 5,824,154** (exact greedy LZ77, 233 blocks): **n/z = 36.00 B** (ratio of sums; per-block median 41.04, p10
   24.12, min 15.15). The BRIEF's 42.5 B (#283) came from 12 raw-text pieces at three corpus positions (holes branch
   `links/copy_parse_bound.py`) and overstates phrase length by 18%. z tracks r closely: **r/z = 2.600** (per block
   2.46-3.03, corr(z, r) = 0.997); **m/z = 4.56** Open visits per phrase. Lex-parse v = 5,754,608 = 0.988 z = 0.380 r.
2. **Copy oracle repriced** (holes.py `copies()`, frozen scheme, parse and phrase-end ranks FREE): all phrases at the
   measured z give net 93.90 ms on `10t_direct` / 66.15 on `10t_par_fused`. The **constructor ceiling** (net - bar) is
   **83.32 / 58.10 ms = 14.3 / 10.0 ns per phrase end**. The BRIEF's 85.7 ms assumed 42.5 B and direct only.
3. **Visits concentrate where phrases are short.** LZ77 phrases >= 64 B hold 84.85% of the bytes but contain only
   **39.87% of Open's visits** (77.65% of long spells). Outside them Open visits every **1.99 B**, inside every 16.8 B.
   Copying long phrases only is capped at a ceiling of 35.91 / 27.07 ms (>= 64 B, 582,015 ends, 61.7 / 46.5 ns per
   end) or 45.77 / 34.40 ms (>= 16 B, 1,030,434 ends). Phrase length is bimodal: 78.8% of phrases are < 8 B and hold 7.1%
   of the bytes.
4. **Phrase ends usually land on Open's retained rows.** Of LZ77 cut rows isa[b], 85.0% are retained (base 12.67%),
   66.9% are L-run heads (that is, Phi cuts; base 7.22%), 56.2% are width-1 runs (base 5.17%), and 13.6% are thick-run
   interiors (base 86.6%). On the 12 blocks, 75.6% are thin-run boundaries (head or tail of a thin run; base 9.0%). Short phrases drive this: after phrases >= 256 B only 60.2% of ends are retained and 37.9%
   are thick interiors (`cut_by_len`, section D).
5. **Sources are rank-adjacent at the phrase start, rarely at its end.** The nearest-in-rank maximal earlier source
   is at rank distance 1 for 50.7% of copies (71.9% of copied bytes) and <= 4 for 74.8% (91.2%); for phrases >= 256 B
   the distance-1 share is 74.2% (corpus, section E). The two strands stay adjacent (twins) for only 51-60% of a
   phrase's bytes. At the last byte the two rows share exactly one byte and are more than 16 ranks apart in 97.4% of
   phrases (adjacent in 0.5%). Sources are far back in the
   text: 42.1% of phrases (24.0% of bytes) copy from more than 128 KB back.
6. **Phi-phrases** (cuts at sa[run heads], count = r): median 1 B (77.97% have length 1). The 10.65% of phrases that
   are >= 8 B hold 91.93% of the bytes; length-weighted mean 484 B. **Irreducible LCPs** (r - 1 per block):
   sum 430,845,155 = **2.055 n**. 79% are < 8, while the 8.4% that are >= 64 carry 80% of the sum; 98.1% of the sum sits
   at thin-run heads.
7. **Multiplicity profile:** 5.17% of text positions sit in width-1 L-runs, 7.49% in runs of width 2-16 and 87.33% in
   runs wider than 16 (71.36% in runs >= 256).
8. **Periodicity is not a lever.** Periodic stretches (q <= 64, length >= 2q) cover 10.08% of the text, but those of
   length >= 32 cover 0.012% and none reaches 64 (q = 1 is capped by RLE1). The longest in the 12 blocks is 55 B
   (block 387, q = 27, `" special political mission, special political mission, "`); the common q = 9 stretch is
   `value":{"value":{"` (18 B). Long repeats are the lever: 74.9% of the bytes lie in a repeat >= 256 B occurring
   elsewhere (12 blocks). All 233 blocks are primitive (max lcp 17,637 < n).
9. **RLE1:** 12,026 patterns (exact match with the cost map). 4,710 of the 5,823,921 LZ77 cuts (0.081%) fall inside a
   pattern (s < b <= s+4), so a phrase-cut emitter must carry the RLE1 state across cuts.

## 1. Definitions and exactness

- Rows and times: sa[row] = t, isa[t] = row (blocks.py conventions). A *cut* b separates b-1 and b. Its **next row**
  isa[b] is the rank a resumed decoder needs, and its **last row** is isa[b-1].
- Row classes: *retained* = Open's retained rows (maximal L run of width <= 16, plus the primary). *Run head/tail* =
  first/last row of a maximal L run. *Thin* = run width <= 16. *Thin boundary* = head or tail of a thin run. *Thick
  interior* = row of a run wider than 16 that is neither its head nor its tail. *width1* = run of width 1.
- **LZ77** is the standard self-referential LZ factorisation of the linear block text T[0..n) in emission order
  (blocks decode independently; T is the RLE1-coded block, bzip2's BWT input). A phrase is the longest previous factor
  LPF[t], or a single literal when LPF = 0. **Source** = the nearest-in-rank earlier occurrence of maximal length
  (PSV/NSV of time in rank order). Its rank distance is therefore the minimum over all maximal-length earlier sources.
  Text distances are measured for that source, which need not be the nearest in the text.
- **No cyclic approximation remains (Lemma L1).** Validated against brute force (`ct.py` self-test: 300 random texts,
  n <= 120, alphabets 1-3, including non-primitive ones).
- **Lex-parse:** at i, copy min(lcp[isa[i]], n-i) bytes from rotation sa[isa[i]-1], or a literal when that lcp is 0 or
  i is at row 0. The scheme is cyclic: a source may wrap and may lie later in the text, so it does not decode
  left-to-right. It is a valid BMS, since every copied byte points to a strictly smaller rotation, and its source is
  always at rank distance 1.
- **Phi parse:** cut T at {sa[k] : k a run head}, which gives r phrases.
- **Irreducible LCP:** lcp[k] at run-head rows k >= 1 (Lemma L2).
- **Periodic stretch:** maximal linear T[a..e) with period q <= 64 and e-a >= 2q, where q is the smallest period
  (q/p is not a period for any prime p | q).
- **Long-repeat coverage(lam):** positions inside some [s, s+MR[s]) with MR[s] >= lam. Here MR[s] is the maximum lcp
  of rotation s with its rank neighbours, capped at n-s; the "previous" variant uses LPF instead.
- **RLE1 pattern:** bzip2 decode semantics: four equal bytes, then a count byte, then reset. A cut b splits the pattern
  starting at s iff s < b <= s+4.
- **Open visits:** retained times. A return word runs to the next retained time; a *long spell* is a word > 16 B.

Lemmas (proof sketches; each checked on data):
- **L1 (LZ77 from the rotation SA is exact).** For j < t, the suffixes at t and at j agree with their rotations on the
  first n-t bytes. Hence lcp_suffix(t, j) = min(rotlcp(t, j), n-t). The maximum over earlier rows of a range-min of
  the LCP array is attained at the nearest earlier row on either side in rank order, so LPF = min(max(lcp to PSV,
  lcp to NSV), n-t) exactly.
- **L2 (irreducible LCPs sit at run heads).** If row k >= 1 is not an L-run head, then LF(k-1) = LF(k) - 1 and
  lcp[LF(k)] = lcp[k] + 1 (capped at n); equivalently PLCP[i-1] = PLCP[i] + 1 for i = sa[k]. Checked exactly on blocks
  1, 41 and 387 (`corpus_cheap.py` law_ok). The irreducible count is r - 1 per block.
- **L3 (head- and tail-cut Phi parses are the same parse, moved by Phi).** Cyclic Phi(i) = sa[isa[i]-1] maps head cuts
  bijectively onto tail cuts. It is a shift on each head-cut phrase [h, h'), and maps that phrase onto the tail-cut
  phrase [Phi(h), Phi(h) + h' - h): no tail cut lies strictly inside by the shift property, and the position after the
  phrase is a tail cut because its preceding bytes differ. Verified phrase by phrase on 8 blocks (`phi_lemma.py`), with
  equal multisets on all 233.

## A. Whole corpus, cheap measures (`corpus_cheap.py`, 233 blocks, 24 s; raw `results/corpus_cheap.tsv`)

| L-run width | runs | % runs | rows (= text positions) | % n |
|---|---:|---:|---:|---:|
| 1 | 10,851,740 | 71.67 | 10,851,740 | 5.17 |
| 2 | 1,601,666 | 10.58 | 3,203,332 | 1.53 |
| 3-4 | 873,906 | 5.77 | 3,004,268 | 1.43 |
| 5-8 | 528,359 | 3.49 | 3,331,052 | 1.59 |
| 9-16 | 530,916 | 3.51 | 6,177,182 | 2.95 |
| 17-64 | 488,982 | 3.23 | 15,007,148 | 7.16 |
| 65-255 | 149,696 | 0.99 | 18,490,788 | 8.82 |
| 256+ | 116,337 | 0.77 | 149,632,152 | 71.36 |
| **1** | 10,851,740 | 71.67 | 10,851,740 | 5.17 |
| **2-16** | 3,534,847 | 23.35 | 15,715,834 | 7.49 |
| **>16** | 755,015 | 4.99 | 183,130,088 | 87.33 |

| lcp value | all rows: count | % rows | irreducible (run-head rows k>=1): count | % of irr | irr sum | % of irr sum |
|---|---:|---:|---:|---:|---:|---:|
| 0 | 20,533 | 0.01 | 18,813 | 0.12 | 0 | 0.00 |
| 1-3 | 10,444,172 | 4.98 | 8,811,178 | 58.19 | 23,433,686 | 5.44 |
| 4-7 | 7,342,567 | 3.50 | 3,157,818 | 20.86 | 13,834,023 | 3.21 |
| 8-15 | 7,741,277 | 3.69 | 627,735 | 4.15 | 6,743,710 | 1.57 |
| 16-31 | 12,551,351 | 5.99 | 573,260 | 3.79 | 12,093,978 | 2.81 |
| 32-63 | 19,750,072 | 9.42 | 677,207 | 4.47 | 29,143,510 | 6.76 |
| 64-127 | 28,049,693 | 13.38 | 597,709 | 3.95 | 54,844,397 | 12.73 |
| 128-255 | 35,952,528 | 17.14 | 213,274 | 1.41 | 37,135,156 | 8.62 |
| 256-1023 | 80,925,469 | 38.59 | 452,250 | 2.99 | 232,502,979 | 53.96 |
| >=1024 | 6,920,000 | 3.30 | 12,125 | 0.08 | 21,113,716 | 4.90 |
| total | 209,697,662 | 100 | 15,141,369 | 100 | 430,845,155 | 100 |

lcp sum 71,297,632,842 (mean 340.0/row); irreducible sum 430,845,155 = 2.055 n, mean 28.45; thin-run heads 14,386,391 (95.0% of heads) carry 422,625,437 (98.1%); thick-run heads 754,978 carry 8,219,718 (mean 10.9)

| Phi-phrase length | phrases | % of r | bytes | % n |
|---|---:|---:|---:|---:|
| 1 | 11,805,503 | 77.97 | 11,805,503 | 5.63 |
| 2-7 | 1,723,145 | 11.38 | 5,118,808 | 2.44 |
| >= 8 | 1,612,954 | 10.65 | 192,773,351 | 91.93 |
| >= 16 | 1,255,449 | 8.29 | 188,752,336 | 90.01 |
| >= 64 | 640,887 | 4.23 | 167,708,319 | 79.98 |
| >= 256 | 240,205 | 1.59 | 118,331,662 | 56.43 |

Phi: r = 15,141,602 phrases, mean 13.85 B, length-weighted mean 484.4 B; head-cut and tail-cut multisets identical on all 233 blocks: True

Per-block spread: median lcp ranges 38..224..360 across blocks (min/median/max); median irreducible lcp is 3 and its p90
is 44 (block medians). Notes: the maximal runs > 16 number 755,015, against 755,021 cost-map `strips`. Seven blocks
have the primary row inside a thick run (54, 63, 101, 216, 231, 303, 415); thin rows 26,567,574 plus those 7 primaries
equal m = 26,567,581. The cause of the 6-strip gap is not verified. RLE1: 12,026 patterns, sum of counts 5,668; on all
233 blocks these equal `block-costs.tsv` rle1_runs and rle1_extra_bytes, and out_bytes - n = sum(count) - patterns.

## C. Whole-corpus LZ77 and lex-parse (`lz_corpus.py`, 4 chunks, 2.7 min; raw `results/lz_corpus.[0-3].tsv`)

| set | blocks | n | r | m | z | n/z | v | n/v | v/z | r/z | m/z | literals | copies rd=1 (% phr / % bytes) | rd<=4 | cut on retained | cut on run head | cut on width-1 | cut in thick interior | lex cut retained / run head | LZ bytes in phrases>=64 | LZ lw-mean | RLE1 | RLE1 split by LZ cut |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| all | 233 | 209,697,662 | 15,141,602 | 26,567,581 | 5,824,154 | 36.00 | 5,754,608 | 36.44 | 0.9881 | 2.600 | 4.56 | 20,533 | 50.7 / 71.9 | 74.8 / 91.2 | 84.97 | 66.91 | 56.19 | 13.65 | 84.86 / 76.96 | 84.9 | 632 | 12,026 | 4,710 |
| fit | 117 | 105,298,817 | 7,632,909 | 13,042,101 | 2,916,970 | 36.10 | 2,882,480 | 36.53 | 0.9882 | 2.617 | 4.47 | 10,274 | 51.2 / 72.1 | 75.3 / 91.2 | 85.13 | 67.63 | 57.21 | 13.35 | 85.05 / 77.23 | 84.9 | 606 | 6,448 | 2,411 |
| held | 116 | 104,398,845 | 7,508,693 | 13,525,480 | 2,907,184 | 35.91 | 2,872,128 | 36.35 | 0.9879 | 2.583 | 4.65 | 10,259 | 50.2 / 71.7 | 74.4 / 91.2 | 84.81 | 66.18 | 55.17 | 13.94 | 84.67 / 76.68 | 84.8 | 658 | 5,578 | 2,299 |

per-block n/z: min 15.15, p10 24.12, median 41.04, p90 44.68, max 47.98
per-block m/z: min 3.35, median 4.58, max 5.63
per-block r/z: min 2.46, median 2.55, max 3.03
corr(z, r) = 0.9968; corr(z, m) = 0.9326; least squares z ~ a*r: a = 0.3801; z ~ a*m: a = 0.2184

Columns: the rd columns give the share of copy phrases (and of copied bytes) whose nearest-in-rank maximal source is at
that rank distance. The cut columns classify row isa[b] for the z - 233 = 5,823,921 cuts. A cut on a run head is a Phi
cut.

## E. Long phrases and the copy oracle repriced (`lz_long.py` corpus pass 2.8 min; `oracle_value.py` via holes.py)

Corpus (233 blocks): n 209,697,662, m 26,567,581, z 5,824,154, Open long spells (return words > 16 B) 1,708,133. Greedy LZ77 phrases by length threshold;
visits = Open retained times in [t, t+l); ends = row isa[(t+l) mod n] (includes each block's final wrap to the primary row).

| length >= | phrases | % of z | bytes % n | mean length | n per phrase | Open visits inside, % of m | long spells inside, % | end on retained row % | end on run head % | end in thick interior % | source rank distance 1 % |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 5,824,154 | 100.00 | 100.00 | 36.0 | 36.0 | 100.00 | 100.00 | 85.0 | 66.9 | 13.6 | 50.5 |
| 8 | 1,256,439 | 21.57 | 93.31 | 155.7 | 166.9 | 52.35 | 94.76 | 67.5 | 41.0 | 30.2 | 63.8 |
| 16 | 1,030,434 | 17.69 | 92.15 | 187.5 | 203.5 | 48.96 | 93.28 | 67.7 | 38.9 | 30.2 | 67.0 |
| 32 | 835,260 | 14.34 | 90.05 | 226.1 | 251.1 | 45.43 | 89.47 | 68.5 | 38.9 | 29.5 | 68.3 |
| 64 | 582,015 | 9.99 | 84.85 | 305.7 | 360.3 | 39.87 | 77.65 | 70.5 | 41.7 | 27.6 | 71.7 |
| 128 | 332,309 | 5.71 | 74.01 | 467.1 | 631.0 | 31.22 | 58.08 | 62.6 | 29.0 | 35.4 | 74.7 |
| 256 | 222,526 | 3.82 | 64.66 | 609.3 | 942.4 | 25.44 | 45.65 | 60.2 | 27.0 | 37.9 | 74.2 |
| 1024 | 6,760 | 0.12 | 6.51 | 2019.7 | 31020.4 | 4.63 | 5.77 | 81.8 | 39.0 | 17.1 | 77.9 |

Visit density: inside phrases >= 64 B one Open visit per 16.8 B; in the remaining 15.15% of the text one per 1.99 B (corpus mean 7.89).

n 209,697,662 m 26,567,581 z 5,824,154 long spells 1,708,133 (BRIEF 1,707,792) long-spell bytes 170,461,048

| oracle (parse + phrase-end ranks FREE) | mode | copies | copied bytes % | visits removed % m | long spells removed % | saved ms | added ms | net ms | net - bar (constructor ceiling) | ns per copy end |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| all phrases at 42.5 B (BRIEF / holes.py) | 10t_par_fused | 4,934,063 | 100 | 100 | 100 | 84.0 | 15.67 | 68.33 | 60.28 | 12.2 |
| all phrases, measured z (n/z = 36.00) | 10t_par_fused | 5,824,154 | 100 | 100 | 100 | 84.0 | 17.85 | 66.15 | 58.10 | 10.0 |
| phrases >= 8 B only, rest chased | 10t_par_fused | 1,256,439 | 93.31 | 52.35 | 94.76 | 50.80 | 6.41 | 44.39 | 36.34 | 28.9 |
| phrases >= 16 B only, rest chased | 10t_par_fused | 1,030,434 | 92.15 | 48.96 | 93.28 | 48.26 | 5.81 | 42.45 | 34.40 | 33.4 |
| phrases >= 32 B only, rest chased | 10t_par_fused | 835,260 | 90.05 | 45.43 | 89.47 | 45.25 | 5.26 | 39.99 | 31.94 | 38.2 |
| phrases >= 64 B only, rest chased | 10t_par_fused | 582,015 | 84.85 | 39.87 | 77.65 | 39.57 | 4.45 | 35.12 | 27.07 | 46.5 |
| phrases >= 128 B only, rest chased | 10t_par_fused | 332,309 | 74.01 | 31.22 | 58.08 | 30.55 | 3.45 | 27.10 | 19.05 | 57.3 |
| phrases >= 256 B only, rest chased | 10t_par_fused | 222,526 | 64.66 | 25.44 | 45.65 | 24.63 | 2.85 | 21.78 | 13.72 | 61.7 |
| phrases >= 1024 B only, rest chased | 10t_par_fused | 6,760 | 6.51 | 4.63 | 5.77 | 4.07 | 0.25 | 3.82 | -4.23 | -625.6 |
| all phrases at 42.5 B (BRIEF / holes.py) | 10t_direct | 4,934,063 | 100 | 100 | 100 | 112.76 | 16.52 | 96.24 | 85.66 | 17.4 |
| all phrases, measured z (n/z = 36.00) | 10t_direct | 5,824,154 | 100 | 100 | 100 | 112.76 | 18.85 | 93.9 | 83.32 | 14.3 |
| phrases >= 8 B only, rest chased | 10t_direct | 1,256,439 | 93.31 | 52.35 | 94.76 | 65.85 | 6.62 | 59.23 | 48.65 | 38.7 |
| phrases >= 16 B only, rest chased | 10t_direct | 1,030,434 | 92.15 | 48.96 | 93.28 | 62.34 | 5.99 | 56.35 | 45.77 | 44.4 |
| phrases >= 32 B only, rest chased | 10t_direct | 835,260 | 90.05 | 45.43 | 89.47 | 58.32 | 5.40 | 52.91 | 42.33 | 50.7 |
| phrases >= 64 B only, rest chased | 10t_direct | 582,015 | 84.85 | 39.87 | 77.65 | 51.04 | 4.55 | 46.49 | 35.91 | 61.7 |
| phrases >= 128 B only, rest chased | 10t_direct | 332,309 | 74.01 | 31.22 | 58.08 | 39.53 | 3.51 | 36.02 | 25.44 | 76.6 |
| phrases >= 256 B only, rest chased | 10t_direct | 222,526 | 64.66 | 25.44 | 45.65 | 31.94 | 2.89 | 29.05 | 18.47 | 83.0 |
| phrases >= 1024 B only, rest chased | 10t_direct | 6,760 | 6.51 | 4.63 | 5.77 | 5.40 | 0.25 | 5.15 | -5.43 | -802.7 |

Notes: for the long-only rows, "saved" applies holes.py's per-row spelling weight (w_m) to the visit fraction and the
long-spell weight (w_long) to the measured long-spell fraction. holes.py itself treats long spells as proportional to
visits. "Added" is exactly holes.py's oracle branch: one chase hop plus one `word_copy_le64_avx2` per copy, plus
`word_copy_chunk32_byte` per copied byte. Weights from the planner: par_fused spell_settle {m 0.4935, long_spells 0.2665,
out_bytes 0.24}; direct spelling {m 0.4846, long_spells 0.1445, out_bytes_all 0.3709}. Hop prices are 1.4331 /
1.6051 ns. This study counts 1,708,133 long spells against the BRIEF's 1,707,792. Block 1 matches exactly; 30 blocks
differ by 1-22 and the definitional difference was not resolved (0.02%).

## B. 12-block census (`lz_census.py` 30 s, `summarize.py`; raw `results/lz_census.json`)

Blocks: fit 47, 120, 194, 85, 5, 41 and held-out 359, 367, 305, 321, 399, 387, taken at m/n quantiles 0, .2, .4, .6, .8
and 1 of each `B.split()` half. The sample's m/n (0.1324) is above the corpus's (0.1267); use C and E for totals.

#### B1. Per block (ids from B.split(): fit = first six, held-out = last six)

| id | split | m/n | n/r | z (LZ77) | n/z | v (lex) | n/v | v/z | v/r | LZ p50 | LZ p90 | LZ lw-mean | Phi p90 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 47 | fit | 0.0723 | 17.59 | 19,286 | 46.67 | 19,040 | 47.27 | 0.987 | 0.372 | 3 | 52 | 592 | 3 |
| 120 | fit | 0.1018 | 16.98 | 20,859 | 43.15 | 20,575 | 43.74 | 0.986 | 0.388 | 3 | 80 | 607 | 8 |
| 194 | fit | 0.1072 | 15.00 | 22,906 | 39.29 | 22,580 | 39.86 | 0.986 | 0.376 | 3 | 66 | 570 | 8 |
| 85 | fit | 0.1133 | 14.39 | 23,614 | 38.11 | 23,291 | 38.64 | 0.986 | 0.372 | 3 | 75 | 587 | 12 |
| 5 | fit | 0.1317 | 15.81 | 23,050 | 39.05 | 22,828 | 39.43 | 0.990 | 0.401 | 3 | 58 | 1034 | 15 |
| 41 | fit | 0.2573 | 6.85 | 47,614 | 18.90 | 47,222 | 19.06 | 0.992 | 0.359 | 3 | 42 | 522 | 8 |
| 359 | held | 0.0889 | 18.35 | 19,252 | 46.75 | 19,047 | 47.25 | 0.989 | 0.388 | 3 | 76 | 752 | 8 |
| 367 | held | 0.1075 | 17.45 | 20,602 | 43.69 | 20,348 | 44.23 | 0.988 | 0.394 | 3 | 83 | 655 | 11 |
| 305 | held | 0.1139 | 16.98 | 21,033 | 42.79 | 20,741 | 43.39 | 0.986 | 0.391 | 3 | 76 | 611 | 12 |
| 321 | held | 0.1230 | 16.46 | 21,607 | 41.65 | 21,384 | 42.09 | 0.990 | 0.391 | 3 | 65 | 677 | 8 |
| 399 | held | 0.1448 | 13.54 | 25,561 | 35.21 | 25,227 | 35.68 | 0.987 | 0.380 | 3 | 68 | 537 | 10 |
| 387 | held | 0.2270 | 6.99 | 46,451 | 19.37 | 45,822 | 19.64 | 0.986 | 0.356 | 3 | 42 | 418 | 6 |
| **all 12** | | 0.1324 | 13.20 | 311,835 | 34.63 | 308,105 | 35.05 | 0.988 | 0.376 | | | 630 | |

n = 10,799,959; r = 818,480; m = 1,429,907; literals 1,060; length-1 copies 11,405; Open visits per LZ77 phrase m/z = 4.59

#### B2. Phrase-length profile (12 blocks): % of phrases with length >= L / % of bytes in them

| parse | count | >= 2 | >= 8 | >= 16 | >= 32 | >= 64 | >= 128 | >= 256 | >= 1024 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| lz77 | 311,835 | 96.0 / 99.9 | 21.2 / 92.9 | 17.3 / 91.7 | 13.8 / 89.4 | 9.6 / 84.2 | 5.3 / 72.9 | 3.5 / 63.6 | 0.1 / 5.0 |
| lex | 308,105 | 96.8 / 99.9 | 22.4 / 93.0 | 18.1 / 91.7 | 14.5 / 89.3 | 9.9 / 83.6 | 5.3 / 71.7 | 3.5 / 62.4 | 0.1 / 4.6 |
| phi | 818,480 | 21.8 / 94.1 | 10.4 / 91.5 | 8.1 / 89.5 | 6.3 / 86.7 | 3.9 / 78.5 | 2.3 / 67.7 | 1.4 / 56.0 | 0.0 / 4.4 |

#### B3. LZ77 source distances (copy phrases; nearest-in-rank earlier source of maximal length)

| rank distance | 1 | 2 | 3-4 | 5-16 | 17-256 | 257-4096 | >4096 |
|---|---:|---:|---:|---:|---:|---:|---:|
| start rows isa[src] vs isa[t]: % phrases | 50.9 | 13.7 | 10.6 | 13.5 | 9.3 | 1.9 | 0.2 |
| start rows: % copied bytes | 72.6 | 11.3 | 7.3 | 6.1 | 2.4 | 0.2 | 0.0 |
| last-byte rows isa[src+l-1] vs isa[t+l-1] (lcp exactly 1) | 0.5 | 0.3 | 0.4 | 1.4 | 20.2 | 54.6 | 22.7 |
| next rows isa[src+l] vs isa[t+l] (first bytes differ) | 0.0 | 0.0 | 0.0 | 0.0 | 0.3 | 6.2 | 93.5 |

| text distance t - src | 1-16 | 17-64 | 65-1K | 1K-16K | 16K-128K | >128K |
|---|---:|---:|---:|---:|---:|---:|
| % phrases | 1.8 | 1.7 | 5.3 | 17.2 | 31.8 | 42.1 |
| % copied bytes | 0.2 | 0.3 | 4.8 | 43.2 | 27.4 | 24.0 |

self-overlapping copies (src + l > t): 0.040% of copies

#### B4. Where cuts land: row classes of the row after the cut isa[b] and of the last byte isa[b-1] (% of cuts)

| class | base (all rows) | LZ77 next row | LZ77 last row | lex next row | lex last row |
|---|---:|---:|---:|---:|---:|
| retained | 13.24 | 85.62 | 83.42 | 85.58 | 83.14 |
| run_head | 7.58 | 67.31 | 65.49 | 77.21 | 76.98 |
| run_tail | 7.58 | 65.97 | 64.31 | 62.36 | 59.70 |
| run_bound | 9.73 | 76.80 | 74.77 | 83.44 | 82.18 |
| thin_head | 7.23 | 66.47 | 64.61 | 73.78 | 73.12 |
| thin_bound | 9.04 | 75.58 | 73.51 | 79.78 | 78.10 |
| thick_head | 0.35 | 0.84 | 0.88 | 3.42 | 3.86 |
| thick_bound | 0.69 | 1.22 | 1.26 | 3.66 | 4.08 |
| thick_interior | 86.07 | 13.15 | 15.33 | 10.77 | 12.78 |
| width1 | 5.42 | 56.47 | 55.04 | 56.12 | 54.50 |
| primary | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 |

LZ77 cuts that are Phi cuts (isa[b] a run head): 67.3%; lex cuts that are Phi cuts: 77.2%; lex cuts that are also LZ77 cuts: 41.2%

| text distance from LZ77 cut b to a retained time | 0 | 1-3 | 4-7 | 8-15 | 16-63 | >=64 | mean |
|---|---:|---:|---:|---:|---:|---:|---:|
| forward (next retained time >= b) | 85.6 | 4.4 | 1.2 | 1.6 | 3.6 | 3.6 | 9.0 |
| backward (last retained time <= b) | 85.6 | 5.2 | 2.2 | 1.4 | 2.7 | 2.8 | 6.8 |

LZ77 phrases containing no retained time: 4.6% of phrases, 1.0% of bytes

#### B5. RLE1 seams (12 blocks)

RLE1 patterns: 303; cuts splitting a pattern (s < b <= s+4): LZ77 240 of 311,823 cuts, lex 310 of 308,093, Phi 387 of 818,468

#### B6. Coverage of T (% of bytes, 12 blocks)

| covered by | >= 2 | >= 8 | >= 16 | >= 32 | >= 64 | >= 128 | >= 256 | >= 1024 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| a repeat occurring elsewhere (max lcp with rank neighbours), length | 100.0 | 95.6 | 94.9 | 93.5 | 90.8 | 82.0 | 74.9 | 8.1 |
| an earlier occurrence (LPF), length | 99.9 | 94.2 | 93.0 | 91.1 | 87.3 | 77.3 | 69.3 | 5.8 |
| a greedy LZ77 phrase of length | 99.9 | 92.9 | 91.7 | 89.4 | 84.2 | 72.9 | 63.6 | 5.0 |

| periodic stretches (smallest period q, length >= 2q) | q1 | q2 | q3_4 | q5_8 | q9_16 | q17_32 | q33_64 | total |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| runs | 171,724 | 63,856 | 7,919 | 908 | 24,298 | 35 | 0 | 268,740 |
| mean run length | 2.1 | 4.1 | 7.7 | 14.3 | 18.0 | 36.5 | - | |
| coverage % (smallest covering q) | 3.32 | 2.41 | 0.19 | 0.10 | 4.06 | 0.01 | 0.00 | 10.08 |

periodic coverage by stretches of length >= 8: 4.686%
periodic coverage by stretches of length >= 16: 4.133%
periodic coverage by stretches of length >= 32: 0.012%
periodic coverage by stretches of length >= 64: 0.000%
periodic coverage by stretches of length >= 256: 0.000%

seconds per block: [2.6, 2.5, 2.5, 2.5, 2.4, 2.5, 2.4, 2.2, 2.5, 2.4, 2.4, 2.7]

## D. Phrase-length split and rank dependencies (12 blocks; `cut_by_len.py` 17 s, `deps.py` 10 s)

| phrase length before the cut | cuts | % of cuts | % of bytes | retained % | run head % | width-1 % | thick interior % |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1-7 | 245,587 | 78.8 | 7.1 | 90.1 | 74.3 | 64.5 | 8.9 |
| 8-63 | 36,349 | 11.7 | 8.8 | 66.3 | 40.7 | 23.5 | 31.3 |
| 64-255 | 18,908 | 6.1 | 20.6 | 78.9 | 50.2 | 37.3 | 19.4 |
| >=256 | 10,979 | 3.5 | 63.6 | 60.2 | 28.4 | 20.0 | 37.9 |

| phrase length | phrases | rank dist 1 % | rank dist <= 4 % | text dist median | text dist > 128K % | src start is a cut % | twin prefix / length (rd 1) |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1-7 | 244,530 | 47.5 | 72.7 | 107,447 | 45.4 | 36.2 | 0.347 |
| 8-63 | 36,351 | 56.0 | 78.3 | 43,610 | 33.5 | 38.0 | 0.393 |
| 64-255 | 18,910 | 71.4 | 90.1 | 33,228 | 27.3 | 43.1 | 0.548 |
| >=256 | 10,984 | 74.7 | 93.2 | 18,648 | 23.9 | 35.7 | 0.596 |

(The first table counts the phrases that end at a cut, so it includes literals and excludes each block's last phrase;
the second counts copy phrases only.)

`deps.py` (12 blocks): the source start s' of a copy is itself an LZ77 cut in 36.8% of copies, and its row is retained
in 82.5%. A cut's row is rank-adjacent (+-1) to the row of an EARLIER cut in 24.2% of cuts, and to the row of an earlier
retained time in 49.1%. Rank-distance-1 copies stay rank-adjacent for 51-60% of their bytes per block; the whole
phrase stays adjacent in about 1%.

## 6. Caveats

- Section B's 12 blocks span m/n by design, so per-phrase percentages there are indicative; sections A, C and E are
  exact corpus totals.
- The source and "text distance" figures are for the nearest-in-rank maximal source. Other maximal sources exist; the
  text-nearest source would give shorter text distances.
- The oracle rows are upper bounds on value and price nothing else: no parse acquisition, no rank construction, no RLE1
  seam handling, no lane scheduling. The long-only rows also assume the chase can resume at a given rank and stop at a
  given time for free.
- "Visits inside a phrase" counts retained times in [t, t+l), including the start. Excluding the starts would lower the
  long-phrase visit share by at most 2.2 points at >= 64 B (582,015 of 26.6M).

## 7. Replay (from `research/inversion-discovery/map/census-text/`)

```sh
python3 ct.py                                          # self-test: LZ77 vs brute force, RLE1, periodic runs
python3 corpus_cheap.py > results/corpus_cheap_totals.txt   # A: 233 blocks, ~25 s
python3 lz_census.py && python3 summarize.py > results/summary12.md   # B: 12 blocks, ~30 s
for k in 0 1 2 3; do python3 lz_corpus.py $k 4; done   # C: ~2.7 min
python3 cut_by_len.py > results/cut_by_len.txt; python3 deps.py   # D: ~27 s
for k in 0 1 2 3; do python3 lz_long.py $k 4; done     # E: ~2.8 min
python3 aggregate.py                                   # A/C/E tables -> results/{corpus_tables,lz_corpus_totals,lz_long_totals}.md
python3 oracle_value.py > results/oracle_value.md      # needs the holes worktree (BRIEF section 3)
python3 phi_lemma.py                                   # L3 check, prints ALL OK
```
Results tables were assembled from `results/{corpus_tables,lz_corpus_totals,lz_long_totals,oracle_value,summary12}.md`
and `results/cut_by_len.txt`.
