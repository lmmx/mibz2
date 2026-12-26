# W1 inventor: text-order reconstruction (copies and resumes)

Angle: rebuild the text in text order from copies of earlier text, and buy each copy's resume rank cheaply,
instead of walking every retained visit. Evidence: E0 exact capture counts on x1 TRAIN (117 blocks), plus a
regime check on 12 distinct DEV blocks. HELD was never read. No timings are used. Units are x1 ms (MODEL.md s0)
unless a line says otherwise. Scripts and outputs are in `waves/W1/text-order-reconstruction/`; s11 has the replay.

## 0. Result in five lines

1. **The paid inversion climb's cheapest decisive test has now been run.** The premise is "resume ranks are bought
   by walking" (pic-DECISION s6).
   - The resume-offset recurrence is exact on all 208,913,377 copy steps of the greedy LZ77 parse, with 0 failures.
   - Priced with the premise's own formula, it costs **20.3-65.0 ms x1** at the byte level across six line
     geometries, and **18.4-51.6** at the visit level.
   - Every geometry is above 14.1, so **the corner's visit leg is closed.**
   - Only the run-table geometries come in under 27.2, and only because the formula omits 196.6 M in-line source
     steps. Charging them at the cheapest sequential read puts every geometry at **>= 33.6**, so **no kernel
     replay is earned**.
2. **In Open's frame the LZ77 resume is essentially never local.** Of 2,752,627 visit-aligned copies, the resume
   keeps the copy's starting offset on only 349 (0.013%). It leaves the source's line on 97.1-99.2%, at every
   geometry.
3. **Co-travel copies (cables) have exact, free resumes** (Lean `cable_delivers`). A 1-bit-per-rank twin bitmap
   that may use any walked partner within +-15 ranks recovers the free-oracle coverage: 0.4446 m at theta 1 and
   0.3020 m at theta 8, with 0 bad words. That removes R9's "copied rows never register / D = 1 sees only the
   nearest partner" obstruction at no coverage cost.
4. **Body B (TBC, twin-bitmap cables in Open's frame) still nets -0.32 [-16.84, +8.71] ms x1 at theta 8: sub-bar.**
   - With tracking fully hidden it nets 5.61, still below near-bar.
   - Its bitmap gives every co-travel copy its cap from an L1-resident window, which removes R9's out-of-band cap
     cost.
   - The binding items are now the value ceiling (co-travel covers <= 0.30 m at theta 8), about 26 ns a copy, and
     per-visit tracking.
5. **Body A (RLR, LZ77 copies with recurrence-logged resumes) is STOPPED**: -64.2 [-122.2, -28.8] even with free
   sources. The recurrence needs the source strand's byte-level rows, which only per-byte traversal provides.

## 1. Inputs read and the prior STOPs this angle touches (exact assumptions)

- **pic-DECISION s6 (paid inversion climb), premise "resume ranks are bought by walking".**
  - Test: run d_{k+1} = d_k + sgn(d_k) * N_k along the greedy LZ77 parse. N_k counts the rows strictly between
    the strands' next rows whose L byte is not T[i+k].
  - Count the steps whose window leaves the source's own 64 B line (each a fresh scattered read at 0.98-1.10 ns).
  - Price one log write per visit, plus those reads, plus one resume hop per phrase.
  - Decision lines: above 12.2-14.1 closes the corner's visit leg; under 27.2 the copy family earns a kernel
    replay.
  - Assumption carried: "40,000/40,000 steps" verified the recurrence (sample only).
- **R10 resume-acquisition-bound (model RS-mem; prior ph `rounds/R10`).**
  - Proved: >= 1.643 probes per resume (bs_A). Proposition W: fooling depths sit in the last lcp window. Local
    rules are fooled on 63-77% of copies.
  - Measured: class-T psi^k tables need >= 186 M pieces; anchor plus tail needs >= 15.1 probes; walk 25.8.
  - Affordable: 3.4-8.3 probes, or 7.33-11.08 ns, per resume.
  - Binding assumption: in RS-mem only run-structure reads are facts. **Source rows are not facts.**
- **R9 f2-lite-in-frame (prior ph `rounds/R9/f2-lite-in-frame.md`, CER.lean).**
  - CER is chain-end registration of D = 1 twins, using the 2 spare link bits. CER-page skips 0.146-0.165 m and
    reaches 0.65-0.83 bar at stage.
  - Cables at D = 15 reach skipped 0.284 m (theta 8) and a free ceiling of 10.48 floors / 20.95 stage.
  - Binding assumptions:
    - (i) copied rows never register, and D = 1 sees nearest partners only;
    - (ii) caps do not fit in 2 bits;
    - (iii) caps from the walker's own link line are useless;
    - (iv) out-of-band caps cost >= one MLP hop per visit (1.33 ns) against a break-even tau* <= 0.378 (sheet) /
      0.162 (real10).
  - Readiness penalty 0.328 for asymmetric (S, Len) lookup. Symmetric CER loses about 1%.
  - Lean `cable_copy` / `cable_delivers`: for ANY link map f and code map c, a stack (a..a+d) twin along h walker
    visits delivers a+d's h codes exactly, and resumes at iter f h a + d. Axioms: propext only.
- **R7 RANKING.**
  - F2 is closed at the realisation convention, with a row-sparse residual (z_A = 6.0 M resumes at <= ~10 ns).
  - Non-orbit-local (S, Len) constructors pay class H >= 6.81 ms.
  - CER and cable copies are orbit-local class-C facts and need no certificate (contract C).
- **P11.2 consumer (prior ph `principal/p11-consumer`).**
  - z = 5,824,154 greedy records (most recent source).
  - K is 42-47 ms x1 in total including settle 13-16; the copy loop alone is 22.6-24.5 cycles a record
    (26.9-29.3 ms).
  - MODEL.md s2 prices the consumer at "42-47 cycles (8.6-9.7 ns) a record". Both readings are carried; see s9.
- **Closure-atlas rows touched (MODEL.md s6):**

  | atlas row | binding cost | reopen only if |
  |---|---|---|
  | F2 copy parse | K 42-47 a record vs kill 38.6; discovery 276 ns/copy | row-sparse decoders with <= ~10 ns non-walk resume acquisition (R10 open) |
  | per-byte traversal | n hops x >= 1.3 ns | (none listed) |
  | copy list from BWT (s5 control) | 276 ns/copy discovery floor vs 33 needed | reject |
  | chain fold (-20% steps, -18% bands) | per-strip guard mispredicts; free fold 9.06-9.79 | a near-free fold |
  | Links -> Output link decoders | m probes x 17.80 > 15.27 | fewer probes than m |

- **Others read:** `map/open-route.md`
  - s0 facts 5-8, and the bands/seal (s2.4d), wiring fill (s2.5) and `edited_length` (s2.6) sections;
  - `tools/blocks.py`, `census/base.py`, `census/out/base-x1-all.tsv`.
- **Prior scripts consulted:** kd `premise_delta_check.py`, `cps_lz77_visits.py`; ph `p11-consumer/lzrec.py`. They
  were not reused; the census here is a fresh exact implementation.

## 2. The recurrence, as used

Conventions are those of `tools/blocks.py`: psi[j] is the L-row of F-row j, x_{t+1} = psi[x_t], and
L[x_{t+1}] = T[t].

- Take a copy with target text position t and source s < t, with strands a_k = isa[s+k] and b_k = isa[t+k]. While
  T[s+k] = T[t+k] = c, psi maps the c-block of F order-preservingly onto the rows with L = c. So b_{k+1} is the
  row reached from a_{k+1} by moving |d_k| rows with L = c in the direction sgn(d_k).
- Hence d_{k+1} = d_k + sgn(d_k) * N_k, where N_k = #{rows strictly between a_{k+1} and b_{k+1} with L != c}.
- So |d| is non-decreasing along a shared context, and the sign is kept. A step "breaks" when N_k > 0.
- The nearest-in-rank earlier source (PSV/NSV of the target row among rows with smaller text position) minimises
  |d_k| at every k on its side. It is therefore the parse source used.
- Co-travel (N = 0 for a run of steps) between two retained rows with |delta| <= 15 is exactly R9's cable
  condition in rank space. Rank space here is the twin chain twin(x) = (code[x+1] = code[x] and
  next[x+1] = next[x] + 1).

## 3. Census method (E0, exact)

**`rs/src/main.rs` (`tor-census`, an isolated crate with no dependencies and its own target dir).**

Per block it loads L, T, sa, lcp and the manifest, and builds isa, runs, retained rows (run width <= 16, or the
primary), C and psi. It then does the following.
- **LPF** by stack PSV/NSV in rotation order, with the match capped at n - pos. The larger match wins; a tie goes
  to the nearer row. Five positions are spot-checked by direct comparison.
- **Byte-level greedy parse** (copy length = LPF, nearest-in-rank source; literal when LPF = 0). At every copy
  step it asserts:
  - T[s+k] = T[t+k];
  - L[a_{k+1}] = L[b_{k+1}] = c;
  - the sign is kept and |d| is monotone;
  - N_k by psi-bucket rank arithmetic;
  - N_k again by a direct count of L when the window is <= 1,024 rows.
- **Six line geometries** for "the window leaves the source's line" (OOL):

  | geometry | OOL when |
  |---|---|
  | L64-aligned | a>>6 != b>>6: a 64 B line of L bytes |
  | run16-aligned | 16 run entries of 4 B a line |
  | rows radius 64 | the window is more than 64 rows wide |
  | runs radius 16 | the window spans more than 16 runs |
  | runs radius 32 | the window spans more than 32 runs |
  | run32-aligned | 32 run entries of 2 B a line |

- **Visit-aligned parse (Open's frame).** Each copy ends at the last target retained visit <= t + LPF. Reported:
  - the resume step's break-freeness (asserted b - a = d_0 when break-free);
  - whether the source start is retained;
  - the resume step's OOL per geometry.
- **Constant-offset co-travel greedy oracles in Open's frame**, theta = 1/2/4/8 minimum visits a copy, seven
  variants (s4 N4). They re-parse after each copy, and a copy closes when b - a != d_0, or at the primary.

**`twin_check.py` (independent numpy/Python check, no Rust).**
- Builds Open's retained-rank link map from the captures: next retained rank in tour order, word = text bytes to
  the next retained visit.
- Builds twin[x] = (word[x+1] = word[x], checked by double hash and then bytes) and nxt[x+1] = nxt[x] + 1. The
  primary's bits are cleared.
- Runs a text-order greedy in three modes, with a chain test over prefix sums of twin bits:
  - NEAREST: the nearest earlier row per side;
  - BEST: any walked partner within +-15 ranks;
  - BEST_STRICT: every co-travelled source visit walked, so no copying from copied regions.
- Asserts, per copy, that every copied target visit is the tour's visit, and that the resume equals the source's
  rank after h steps plus delta and is the tour's next visit.
- Counts word mismatches ("bad").

**Supplementary scripts.**
- `twin_dist.py`: source distances of BEST_STRICT copies, on 12 train blocks.
- `twin_class.py`: twin pairs by word class, on 12 train blocks.
- `twin_agg.py`, `agg.py`: aggregation.
- `price.py`: every price in s5 to s7.

Scale to x1: visit terms by m (x 2.0371), byte and phrase terms by n (x 1.9915). The x1 totals are those of
`census/out/base-x1-all.tsv` (m 26,567,581; n 209,697,662).

## 4. New invariants (TRAIN, exact)

TRAIN totals: n 105,298,817; m 13,042,101; z 2,916,970 (10,274 literals); n/z 36.10. z scaled by n is 5,809,009,
against P11.2's 5,824,154.

**N1. The recurrence is exact, and breaks are spread through the copy.**
- Verified on **208,913,377/208,913,377** steps (byte plus visit parse) by rank, 199,957,884 of them also by
  direct count, with 0 failures. The sign is kept and |d| is monotone on every copy.
- Byte-level greedy:
  - 2,906,696 copies, 105,288,426 steps (36.22 a copy);
  - 10,064,779 breaks, i.e. 0.0956 a step and 3.46 a copy (6.69 a copy for copies >= 256 B);
  - **47.9% of steps lie after the first break**, so the offset changes early and repeatedly, not only at the end;
  - |d_0| <= 15 on 0.880 of copies, and |d_0| = 1 on 0.512.

**N2. In Open's frame the LZ77 resume is never the copy's own offset, and is non-local.**
- The visit-aligned parse has 2,752,627 copies covering 13,016,206 visits = 0.9980 m; 61.8% of copies span 2-3
  visits.
- The resume step is break-free on **349 copies (0.00013)**.
- Its window leaves the source's line on **0.9911 / 0.9920 / 0.9810 / 0.9842 / 0.9708 / 0.9841** of copies
  (L64-aligned, run16-aligned, rows radius 64, runs radius 16, runs radius 32, run32-aligned).
- The source start is a retained visit on 0.9345 of copies.
- So the resume is a fresh fact on more than 97% of copies at every geometry. This is P5's non-local resume, now
  exact at the visit level.

**N3. Decisive-test counts (byte level, TRAIN; per-copy OOL in brackets):**

| geometry | OOL steps | OOL per copy |
|---|---:|---:|
| L64-aligned | 25,941,004 | 8.92 |
| run16-aligned | 8,397,076 | 2.89 |
| rows radius 64 | 15,471,722 | 5.32 |
| runs radius 16 | 7,400,167 | 2.55 |
| runs radius 32 | 6,559,020 | 2.26 |
| run32-aligned | 7,649,904 | 2.63 |

At the visit level the counts are 19,989,428 / 7,400,174 / 10,813,229 / 6,527,845 / 5,771,477 / 6,739,668 over
103,624,951 steps.

**N4. Co-travel (cable) coverage: any-partner discovery recovers the free oracle under strict walked semantics.**

Twin bits: 5,800,662 = 0.4448 m. Skipped visits / m at theta = 1 / 2 / 4 / 8 (TRAIN; bad words = 0 in every mode):

| rule | th 1 | th 2 | th 4 | th 8 | copies at th 8 (TRAIN) |
|---|---:|---:|---:|---:|---:|
| free oracle (Rust; nearest-in-rank, nothing walked required) | 0.4426 | 0.3945 | 0.3553 | 0.3066 | 99,715 |
| Rust v2: nearest earlier row per side, source start walked | 0.3525 | 0.3099 | 0.2770 | 0.2351 | 78,967 |
| Python NEAREST (same rule, independent code) | 0.3553 | 0.3111 | 0.2777 | 0.2354 | 79,209 |
| Python BEST (any walked partner, +-15 ranks) | 0.4447 | 0.3928 | 0.3534 | 0.3049 | 101,953 |
| **Python BEST_STRICT (every source visit walked)** | **0.4446** | **0.3876** | **0.3482** | **0.3020** | **120,419** |
| Rust: + same aligned 8-rank line, walked | 0.3475 | 0.3109 | 0.2803 | 0.2408 | 79,730 |

All copy counts are exact TRAIN sums (`out/train.jsonl` field `cf`, variants 0/2/6; `out/twin_train.jsonl`).

- NEAREST against Rust v2 agrees within 0.13-0.80% (ratio 1.0080 / 1.0038 / 1.0024 / 1.0013). The causes are path
  dependence, primary handling and the last-visit wrap.
- Taking any walked partner within 15 ranks adds +0.0666 m at theta 8 over nearest-only.
- Strictness (sources never copied) costs only 0.0029 m at theta 8. **So R9 obstruction (i) does not bind once
  discovery may use any partner in the twin window.**
- This agrees with R9's cable D = 15 ceiling (0.284 m at theta 8, R9 sample).

**N5. Copy sources are far in the output.** BEST_STRICT copies on 12 train blocks (ids 0, 10, ..., 110), by source
distance:

| theta | copies | < 4 KiB | 4-32 KiB | 32-256 KiB | >= 256 KiB | bytes a copy |
|---|---:|---:|---:|---:|---:|---:|
| 4 | 31,671 | 0.3845 | 0.1902 | 0.1829 | 0.2424 | 98.6 |
| 8 | 12,326 | 0.2524 | 0.2532 | 0.2079 | 0.2865 | 193.9 |

About 29% of theta-8 sources lie beyond L2 reach.

**N6. Twin classes.** On the same 12 blocks there are 573,590 twin pairs:

| class | share |
|---|---:|
| 1-byte literal words | 0.7051 |
| 2-16 B short words | 0.1970 |
| LONG words | 0.0978 |

Short codes are not deduplicated across bands (map s2.4d). So a code-equality bitmap keeps a short-word twin only
when both ranks share a band; this is the main reason f_real's lo is 0.75. RLE1-edited rows get unique codes and
therefore lose their twin bits automatically.

**N7. Bitmap residency.** On x1 TRAIN, m/8 is 13.61 KiB on average and 28.27 KiB at most. It is <= 16 KiB on
80.3% of blocks and <= 24 KiB on 94.9%. A second (walked) bitmap doubles this.

**N8. Regime check, many short contexts (distinct DEV, 12 blocks: 0, 250, ..., 2750; DEV split only).**
- n/z = 20.69; the recurrence holds on 21,477,536 steps with 0 failures.
- Breaks a step are 0.186, twice x1.
- Resume break-free on 0.00010; out of line on 0.975-0.994.
- The test, priced at the x1-scaled count, costs 36.7-87.6 (byte) and 33.1-76.2 (visit): worse than x1.
- Co-travel free coverage is 0.4269 / 0.3703 / 0.3141 / 0.2536 m, with shorter copies (26-128 B).
- So the campaign's target regime makes resumes dearer and co-travel copies shorter.

## 5. The decisive test: price and verdict

The premise formula is, in x1 ms: m_x1 * 0.068 + (OOL_x1 + copies_x1) * [0.98, 1.10] ns. Copies x1 are 5.79 M
(byte) and 5.48 M (visit).

| geometry | byte level | visit level |
|---|---:|---:|
| L64-aligned | 58.11-65.00 | 46.19-51.63 |
| run16-aligned | 23.87-26.57 | 21.62-24.05 |
| rows radius 64 | 37.67-42.07 | 28.28-31.52 |
| runs radius 16 | 21.92-24.38 | 19.92-22.14 |
| runs radius 32 | 20.28-22.54 | 18.44-20.48 |
| run32-aligned | 22.41-24.93 | 20.33-22.60 |

- **The visit leg is closed.** Every cell is above 14.1, including the most generous run-table geometry.
- **The kernel replay is not earned.** The formula prices the OOL steps but treats in-line steps as free. Each
  in-line step still needs the source's next byte-level row a_{k+1}, plus a window count on its line.
  - In-line steps number 196.6 M x1 even at the most generous geometry (runs radius 32: 105,288,426 - 6,559,020,
    scaled by n).
  - Their cheapest possible charge is a sequential 4 B log read at the store floor of 0.068 ns, i.e. 13.37 ms.
    That lifts the best cell to 20.28 + 13.37 = **33.65 > 27.2**.
  - The log must also be written, n x 4 B at 0.068 ns, i.e. 14.26 ms and 0.84 GB per x1: **47.9 ms**.
  - In Open's frame those rows do not exist at all. The chase visits retained rows only; rows inside runs longer
    than 16 are never formed. Producing them is per-byte traversal (atlas: n hops x >= 1.3 ns = 272.6 ms).
- **Verdict: resume ranks are bought by walking, confirmed with exact counts.** The recurrence gives no non-walk
  resume.

**R10 row-sparse F2 question, answered for this operation.**
- If the source strand's byte-level rows were free facts (class B2), the recurrence would need only OOL + 1 fresh
  reads a resume: 3.26 (runs radius 32), 3.55 (runs radius 16), 3.63 (run32), 3.89 (run16); 6.32 and 9.92 at the
  row/L-byte geometries. That is inside R10's 3.4-8.3 affordable band.
- In RS-mem, however, each byte step's source row is itself >= 1 probe. That gives >= 36.2 + 3.26 = **39.5 probes a
  resume**, about 5-12x the affordable band.
- R10's window stays open but is not entered by the recurrence. Any operation that enters it must avoid reading
  the source strand per byte.
- N2 adds that a visit-level shortcut fails too: the resume changes offset on 99.987% of copies.

## 6. Body A: RLR, recurrence-logged resumes for greedy LZ77 copies (STOP)

The bodies are given in MODEL.md s7 form, constructor first.

1. **Signature.**
   - Input: Open's construction, plus a byte-level source row log per decoded source.
   - Intermediate: LZ77 records (S, Len), with the resume computed by the recurrence along the logged source
     strand.
   - Output: bytes by wild copy.
   - Replaces: chase and spelling on 0.998 m of visits.
2. **Constructor.** Byte-level row log, n x 4 B at 0.068 = **14.26**. This assumes the rows are free, which they
   are not (s5). Sources are taken as free: the atlas floor of 276 ns a copy would be 1,598 ms.
3. **Consumer.**

   | item | ms x1 |
   |---|---:|
   | LZ77 records, 5.79 M x 8.6-9.7 ns | 52.68 [49.78, 56.15] |
   | resume, premise formula | 21.41 [20.28, 24.38] |
   | in-line steps, 196.6 M x 0.17 [0.068, 0.37] | 33.42 [13.37, 72.75] |

4. **Removed.** 0.998 m x 2.17 [1.71, 2.6] = 57.54 [45.34, 68.94].
   - **Net -64.2 [-122.2, -28.8].**
   - With the P11.2 reading of K (42-47 ms in total): -56.1 [-113.1, -21.0].
   - With the formula only (in-line steps and log free): -16.6 [-35.2, -1.1], or -8.4 [-26.0, +6.7] under the
     P11.2 reading.
5. **Traffic.** +8 B/B (log write plus read) against a total cap of 3.39 B/B. The working set gains a 3.4 MiB
   block log, beyond the 2 MiB L3 share.
6. **Exactness.** The recurrence is exact (N1) and LZ77 copies are exact by definition. Malformed input: as Open;
   any record or log inconsistency refuses to R1.
7. **Atlas.** It falls inside F2 copy parse, per-byte traversal and copy list from BWT. It does not escape any of
   them: it needs both free sources and byte-level rows.
8. **Witness.** `rs/target/release/tor-census DATA x1 ID...` and `agg.py` (s11).

**Verdict: STOP.** The binding cost is that the recurrence's in-line steps need byte-level source rows, which per
N2 are needed on > 97% of resumes. Even when they are free, the consumer K plus the formula's resume (74.1)
exceeds the removed 57.5.

## 7. Body B: TBC, twin-bitmap co-travel copies in Open's frame (sub-bar)

**1. Signature.**
- Input: Open's final `edges[0..m]`, after wiring and `edited_length`.
- New intermediate: an m-bit twin bitmap W, W[x] = (edges[x+1] == edges[x] + 1), meaning equal code and
  consecutive next rank. Bits are cleared at the primary, at the 96 anchor ranks and at their predecessors.
- Chase additions:
  - per-lane live-stack state, an m-bit walked bitmap, and an epoch-tagged registration table (16 B records);
  - a COPY token in the u16 page tape; the emit copies earlier output bytes.
- Replaces: chase plus spelling on copied visits (forward copies), or the chase only (reversed copies).

**2. Constructor (first).**
- K1 computes the twin bits in the wiring fill, as an in-register compare within each band's dst span. At the
  ~3,553 band edges per block it merges with one compare. Bits for the <= 4,096 edited rows are cleared after
  `edited_length`. The 14 KiB zero fill is included.
- Price: m x 0.05 [0.035, 0.13] ns = **1.33 [0.93, 3.45]**. The hi end is a separate streaming pass over the
  456 KB edges array.
- No sort, no new allocation per block. Tables are reused, and the epoch tag removes the registration-table zero
  fill.

**3. Consumer delta (theta 8; counts are BEST_STRICT x f_real 0.85 [0.75, 0.95]).**

Skipped visits are 6.82 M x1 (0.257 m) and copies 0.209 M x1.

| item | formula | ms x1 |
|---|---|---:|
| tracking: per chased visit | bitmap window load + up/down run lengths + live-offset mask + walked bit, 0.30 [0.12, 0.60] ns x 19.7 M | 5.92 [2.27, 12.33] |
| registrations | 1.3 [1.1, 1.6] per copy x 2.1 [1.8, 5.3] ns (record + flag RMW in the partner's link spare bit) | 0.57 [0.46, 1.56] |
| copy event, chase | flag branch mispredict + record probe + lane resume latency, 6.0 [5.0, 9.0] ns | 1.25 [1.17, 1.66] |
| forward copy, emit | escape 3.65 + source offset resolution + wild-copy issue, 14.6 [10.6, 22.6] ns, plus source lines by N5 distance | 3.08 [2.76, 5.92] |
| reversed copy | remote tape page read, 4.45 ns x 0.315 [0.25, 0.40] of copies | 0.29 [0.26, 0.33] |
| emit offset table | one u32 per 32 codes | 0.25 [0.17, 0.42] |
| **total** | | **11.36** |

Source lines use the N5 shares: L2 at 1.33, L3 at 4.45 (hi: DRAM at 20 ns a line).

**4. Removed and net.**
- Removed: skipped x [(1 - rev) x 2.17 + rev x 1.04] = **12.37 [8.82, 16.73]**.
- **Net -0.32 [lo -16.84, hi +8.71].**

| variant | net ms x1 |
|---|---:|
| theta 4 | -4.39 [-25.09, +6.04] |
| tracking fully hidden (tau = 0), theta 8 | 5.61 [-4.51, +10.99] |
| tracking fully hidden (tau = 0), theta 4 | 1.22 |
| bookkeeping x 1.3 | -3.73 |

- Break-even tau for the bar is negative at both thetas: the bar is unreachable even with free tracking at
  central prices.
- Family free ceiling (theta 1, all forward, f_real 1, 2.6 ns, zero bookkeeping): **30.7** = 23.6-28.2% of the
  destination gap.

**5. Traffic and working set.**

| structure | size |
|---|---|
| twin bitmap | 13.6 KiB (L1 on 80% of blocks) |
| walked bitmap | 13.6 KiB |
| registration table | ~32 KiB (L2) |
| offset table | 13.6 KiB |
| **total** | **~74 KiB** |

- The two bitmaps together (27 KiB) contend with the chase's L1 use. Spill moves tau toward the hi end.
- Traffic: far copy sources are 0.209 M x 0.685 x 0.29 x ~258 B, about 10.6 MB per x1. That is +0.05 B/B if all
  come from DRAM and about 0 if they hit L3; central +0.02.
- No structure is removed and no cliff credit is claimed.

**6. Exactness and malformed input.**
- Spelling is a function of the code alone: `edited_length` makes every code spell post-RLE1 bytes (map s0.7,
  s2.6). Twin bits come from the final edges.
- Lean `cable_copy` / `cable_delivers` (R9 CER.lean, any f and c) then gives the following. The copier's h codes
  equal the walker's h codes, so its output bytes equal the walker's bytes, and its resume is the walker's rank
  after h steps plus delta.
- Anchors and the primary are excluded by clearing their twin bits. So no copy passes a sentinel, and a lane still
  stops at its sentinel. Visit counts per lane are unchanged (h is added), so `taken == m` and the cycle check see
  the same values.
- Because the theorem holds for any f, a malformed link map yields exactly the output and refusals that walking
  would. TBC adds no refusal point.
- Every failure of TBC degrades to plain Open, because copies are optional:
  - table full, a flag with no matching record, or a stack interrupted by a page boundary: do not register, or
    walk normally;
  - a reversed copy is spelled from the walker's tape.
- The CRC covers the same output bytes, so tiling is unchanged.
- The 2 spare link bits are zero by construction (codes are bounded by the dictionary stop check). The flag uses
  one of them.

**7. Atlas and the R9 stop.**
- Escaped: R9 obstruction (i) (N4: strict coverage matches the free oracle), (ii) (no cap in the link word), and
  (iii) and (iv) (the cap is computed from an L1 bitmap window per visit, not from an 8-bit side array at 1.33 ns).
- Not escaped: the value ceiling. Co-travel copies end at the first offset change, and N1 says the offset changes
  3.46 times a copy, so they cover <= 0.30 m at theta 8.
- Also not escaped: per-copy events (about 26 ns all-in) and per-visit tracking. R9 estimated tau 0.478 for cable
  in-loop, inside the band used here.

**8. Witness.** `twin_check.py` (coverage, exactness asserts), `twin_dist.py`, `twin_class.py`, `price.py` (s11).

**Verdict: sub-bar.** The central net is below 5.9 even with tau = 0.

- **Reopen line:** a native A/B showing Open's chase absorbs the cable bookkeeping at tau <= 0.02 ns a visit AND
  the copy event at <= 15 ns all-in. Only together do they reach near-bar (>= 5.9) at theta 8.
- No candidate exists in this family at these coverages.

## 8. FORECAST (FROZEN 2026-12-26, before any HELD read; HELD never read)

| key | body | constructor | consumer delta | removed | net central | net [lo, hi] | traffic B/B | ws KiB | verdict |
|---|---|---:|---:|---:|---:|---|---:|---:|---|
| RLR | recurrence-logged resumes for greedy LZ77 copies | 14.26 | 107.51 | 57.54 | -64.2 | [-122.2, -28.8] | +8.0 | ~3,516 | stop |
| TBC-8 | twin-bitmap co-travel copies, theta 8 | 1.33 | 11.36 | 12.37 | -0.32 | [-16.84, +8.71] | +0.02 | ~74 | sub-bar |

Frozen predictions a checker can test on HELD (x1 ord >= 117) with the same scripts. The Python scripts assert
train ids, so a checker lifts that assert only after reproducing TRAIN.

| quantity | TRAIN value | predicted HELD band |
|---|---:|---|
| recurrence failures | 0 | 0 |
| byte-level OOL per copy, runs radius 32 | 2.26 | 2.0-2.6 |
| visit resume break-free share | 0.00013 | <= 0.001 |
| resume out of line, every geometry | >= 0.9708 | >= 0.95 |
| BEST_STRICT skipped/m at theta 8 | 0.3020 | 0.27-0.33 |
| BEST_STRICT skipped/m at theta 1 | 0.4446 | 0.41-0.48 |
| decisive test, minimum over geometries (formula) | 18.44 visit / 20.28 byte | > 14.1 |

## 9. Counterevidence, caveats, unknowns

- The decisive-test geometry is my reading of "the source's own 64 B line of links". The verdict holds at all six
  geometries, including the generous run-table ones (16 or 32 runs a line), and at both parse granularities.
- f_real (0.85 [0.75, 0.95]) and rev (0.315 [0.25, 0.40]) come from R9's D = 1 lanes measurement. Their transfer to
  D <= 15 is unverified.
  - A 12-lane, 96-anchor wall-time simulation would settle them.
  - It cannot change the verdict: TBC is sub-bar even at f_real 0.95 with tau = 0 central.
- The registration count per copy (1.3 [1.1, 1.6]) follows R9's cable regs/copies of about 1.01. A walker-side
  design that registers every maximal (offset, run) could need 2-3x. That adds <= 1.2 ms.
- Code-equality twins versus word-equality twins (N6): the Python coverage uses word equality. Short-word twins
  (19.7%) across band boundaries would be lost, covered by f_real's lo end.
- **Correction candidate for MODEL.md s2/s6 (not applied; principal's call).** "LZ77 record consumer 42-47 cycles
  (8.6-9.7 ns) a record" appears to restate P11.2's 42-47 **ms x1 total** (settle 13-16 included; copy loop
  22.6-24.5 cycles a record) as cycles a record.
  - Body A carries both readings.
  - The STOP holds under either reading.
- No VM timing was taken. Every price is a MODEL.md s2 unit price or a stated derivation from one.

## 10. Next questions

1. Is there a resume operation that avoids the source strand's byte-level rows? It would need to be an O(1)
   resume-offset rule using only run-table reads at the copy end. N2 says the offset changes on 99.987% of
   copies, so it would have to read the target side directly, and that is what R10's 1.643 bound covers.
2. Could Open's chase absorb cable bookkeeping for free? This is R9's typed hole widened to D <= 15. A native A/B
   of the chase with and without about 8 extra uops a visit decides it. The TBC reopen line needs tau <= 0.02 ns.
3. Does a multi-offset copy (one event spanning several co-travel segments of the same source pair, re-reading
   the bitmap at each offset change) cut copy events enough? It would need about 3x longer copies at the same
   event price. N1's 3.46 breaks a copy bound the gain at about 3.5x events.
4. On distinct-like blocks (N8: breaks twice as frequent, copies 26-128 B), is any copy family in Open's frame
   above zero at all? The x1 numbers suggest not.

## 11. Replay (files in `waves/W1/text-order-reconstruction/`)

```
sh /home/user/mibz2/research/uc-intermediate/waves/W1/text-order-reconstruction/run_all.sh
```

The script runs these steps, all on TRAIN or DEV only:
- build `rs/` with its own target dir;
- `tor-census` over TRAIN, producing `out/train.jsonl` and then `out/train.agg.txt`;
- `tor-census` over 12 DEV blocks, producing `out/dev12.jsonl` and `out/dev12.agg.txt`;
- `twin_check.py` over TRAIN, producing `out/twin_train.jsonl` and `out/twin_train.agg.txt`;
- `twin_dist.py` and `twin_class.py` over 12 train blocks;
- `price.py`, producing `out/price.txt`.

Data: `UC_DATA`, default `/tmp/claude-0/s/999598212557/scratchpad/uc/data`.

Output digests (sha256 prefix):

| file | digest |
|---|---|
| out/train.jsonl | fb1edf25a1d1fbaa |
| out/dev12.jsonl | 3ab30e1eefb9f4c4 |
| out/twin_train.jsonl | 3cbf7a067dae87be |
| out/twin_dist12.jsonl | d5a5f5fa5e205c30 |

Line order of the parallel runs may differ, so compare sorted lines.
