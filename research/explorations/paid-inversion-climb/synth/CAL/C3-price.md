# C3 price: Runs->Strips+ThinQ by an ordered phrase column (tier suppression before Pass 1)

Pricing worker C3 of the price-screen calibration. Blind: priced from first principles on the allowed
inputs only (synth README/tools, captures, vocab/prices.md, research/cost-map, research/lean-bwt, the
shipped source at /home/user/scratch/pic/base/src); no record of prior outcomes was read. Build-free:
Python 3 + numpy on the captures; the Python run time is search effort and is not charged. Every ms below
is charged decoder CPU (x1, 10t_direct); no whole-call wall time was measured for this body.
Pins: decoder origin/master `10ffe9de12b6`, captures per `../../captures/MANIFEST.json`.

**Verdict: PRUNE (on the estimate).** lb 28.8 ms, est 88.5 ms (cheapest exact variant I can write; 123 ms
with the stated dense-symbol Pass 1 interface), bookkeeping 84.7 ms, against a 46.0 ms budget (40.7 after
removing the budget's stale chase credit). The PRICED lower bound alone does not exceed the budget; the
estimate exceeds it over the whole sensitivity range (56-152 ms). The stated premise, "a pass over the
MTF/RLE2 run stream", is refuted: 96.8% of retained parts need image rows the pass has not reached.

## 1. The body as priced

Candidate: suppress every row y with g(L[y]) < g(F[y]) for monotone tiers g, so Open keeps fewer rows,
and translate the run stream into the runs Pass 1 consumes, at most 2.82 ns per original run (46.0 ms x1
over 16.32M records).

What exactness demands (Sections 2, 4): the retained set R is the rule set exactly. Each retained row x
then carries a **phrase**: L[x] preceded by the bytes of the suppressed rows on its LF chain,
phrase(x) = E'(LF x) + [L x] with E(y) = E'(LF y) + [L y] on suppressed y (E' empty on retained rows).
Because a suppressed step strictly lowers the F-tier, phrases are strictly tier-increasing in text order
and have at most K bytes (K tiers). The translated column over R is the column of phrases; Pass 1 must
consume (phrase symbol, length), not bytes: the shipped Pass 1's state is byte-indexed (`First` and
`StripState`: `thin`, `thick`, `thick_rows: [u32; 256]`, open.rs:322, :346; `slots: &mut [Slot8; 256]`,
:463; records `byte << 8 | len` cut at 127, runs.rs), `Strip.byte` is a u8 (open.rs:52), the elimination
spells bytes (`Tile.symbol` 0..255 = one byte, 256 = exit, :72) and a band's code has 24 bits (`Band`, :82).

Tiering: the stated reduction needs the finest tiering. Identity tiers g(b) = b give 40.4% fewer Open rows
and 0.6055 phrase runs per maximal run on the x1 captures (claim: 39.4%, 15.14M -> 9.32M = 0.6156).
Coarser tiers keep less of the saving (x1, fraction of rows suppressed / Open rows kept / phrase runs per
run; K>2 splits chosen greedily for suppression on the x1 L-F pair counts): identity 48.8% / 0.596 / 0.606;
K=8 (0x26 0x34 0x42 0x65 0x6a 0x72 0x75) 43.7% / 0.696 / 0.710; K=4 (0x34 0x6a 0x72) 36.1% / 0.788 / 0.805;
K=2 (0x34, the best single split) 20.2% / 0.828 / 0.831. Identity tiers are priced below; K=2 is pruned
by its own PRICED lb (Section 8).

## 2. Semantics

- **Lean.** No theorem in research/lean-bwt states an ordered-decoder or tier/phrase law (searched all
  theorem names, `tier`, `phrase`, `ordered`, `prefix`). Nearest: `subsetTour_bwt`
  (LeanBwt/TwoStepSelection.lean:117), exact readout of the first-return tour from any retained R
  **containing the primary row**; `lf_lt_lf_iff` (BWT.lean:61), `lf_const_run_translate` (BWT.lean:140),
  `first_emitted_byte_eq_F` (MathBridges.lean:73), `monotone_FCol` (MathBridges.lean:332). The cited
  "ordered-decoder theorem" is not in the library: UNKNOWN as a citation.
- **Argument (paper).** For retained x, LF_R(x) is the row of phrase(x)·rot(x). If phrase(x) is a proper
  prefix of phrase(x'), the next byte of x' has tier > tier(last byte) >= tier(F[x]), so g monotone gives
  F[x] < that byte. Hence LF_R(x) = C'[phrase(x)] + rank_phrase(x) with phrases in lexicographic order,
  prefix first, for any column (rows are ordered consistently with forward words for every column).
- **PROVED (finite, exhaustive).** On #4010's exhaustive suite (4,476 blocks: every binary column n <= 8,
  ternary n <= 6, the suite's primaries; arbitrary columns: 3,769 multi-cycle, 737 with p rule-suppressed,
  longest phrases 1/2/3 bytes in 364/3,830/282 blocks): LF_R from the phrase column alone equals the chased
  first return, and the forward decode from the phrase column with the mark relocated equals the plain
  inverse `out[k] = L[psi^(k+1)(p)]`: 0 mismatches on both (Replay R2).
- **Captures (empirical, 16/16).** LF_R identity: 0 mismatched rows on all 16 blocks; decoding the
  pre-RLE1 text from the phrase column alone is exact on all 16 (Replay R1 `--decode`).
- **Counterexample (forced primary).** The shipped Open kernel keeps p retained. p is rule-suppressed in
  12 of 16 blocks (6/8 x1). Forcing p into R breaks the identity on 5 of 8 x1 blocks (22,215 rows
  misplaced; x1-b1 17,532). So the mark must move to (x, k) with LF^k(x) = p: the tour starts inside x's
  phrase and wraps k bytes (k = 1 or 2 on the captures). `subsetTour_bwt`'s hypothesis (mark in R) fails
  here; the relocated readout is checked (above), not proved in Lean.
- **One pass is impossible.** Suppressed rows map behind (LF(y) < y, as L[y] < F[y]): 0 of 298,297
  suppressed parts reach ahead. Retained parts map into bucket L[x] >= F[x]; when L[x] > F[x] the image lies
  in a later bucket, so strictly ahead of x (bucket order). Counted: 96.8% of 387,742 x1 retained parts need
  image rows not yet processed (96.9% on all 16). E must be built forward first; phrases of
  retained rows after it.
- **Phrase length.** Max 7 bytes (x1), 8 (dev); identity tiers do not bound it (any strictly increasing
  byte run, e.g. "0123456789", exceeds 8). Packed u64 phrases need an overflow check and a fallback.

## 3. Counts (identity tiers; ratios per maximal run of L; x1 totals at 15.14M maximal runs, 16.32M records)

| quantity | x1 / run | dev / run | x1 total |
|---|---:|---:|---:|
| rows suppressed (of n) | 48.76% | 49.17% | 102.3M rows |
| parts (runs split at the threshold C[c+1]) | 1.000003 | 1.0 | 15.14M |
| suppressed / retained parts | 0.4348 / 0.5652 | 0.431 / 0.569 | 6.58M / 8.56M |
| A segments (suppressed part x image E-piece) | 0.4609 | 0.4825 | 6.98M (0.39M beyond the first) |
| B segments (retained part x image E-piece) | 0.6153 | 0.6547 | 9.32M (0.76M beyond the first) |
| multi-segment parts (A + B) | 0.0384 | 0.0405 | 0.58M |
| E-pieces, maximal (position-indexed state) | 0.6162 | 0.6314 | 9.33M |
| phrase-column maximal runs (Pass 1 input) | 0.6055 | 0.6409 | 9.17M (merges 0.15M) |
| phrase thick strips | 0.0193 | 0.0143 | 0.604 x shipped strips |
| Open rows (thin rows of the phrase column) | m2/m 0.5963 | 0.6291 | 26.57M -> 15.84M |
| distinct phrases D (block sums) | 0.0487 (4,177/block) | 0.0444 (5,387/block) | 0.737M |

Structure used to make the constructor as cheap as possible: within a run of byte c, suppression is the
suffix at row C[c+1] (2 splits in 686k runs); images of retained c-rows are the prefix
[C[c], C[c] + R_c) of bucket c and images of suppressed c-rows its suffix, so per-byte cursors walk
monotonically and never skip in B (one search per byte per block in A).

## 4. The cheapest exact constructor I can write down (what is charged)

- **A1** (all records): the front additionally emits each record's row position and byte rank (it already
  counts each byte's rows); after the front, C and C[c+1] are known and one branch-free compaction pass
  classifies every record and appends it to the suppressed or the retained part list. A1 cannot fuse into
  the front (the threshold needs the final counts) and the classification must be branch-free: as a
  branch it would mispredict about 40% of records (0.4 x 16.32M x 3.65 ns = 23.8 ms, not taken).
- **A2** (suppressed parts, row order): cursor[c] walks the E-structure over the part's image (complete,
  behind), emitting E-pieces (end, packed E <= 8 bytes + length, exit row in R coordinates).
- **B** (retained parts, row order, after A2): cursor[c] walks the finished E-structure over the image,
  emitting phrase pieces (merged when equal) with their exits straight into Pass 1 (fused).
- **LF state.** Cheapest: carry exits (LF_R by translation) so no lexicographic order and no symbol ids
  are needed; ThinQ becomes D-way per-phrase streams written at their exits; codes carry packed phrases.
  As stated (Pass 1 consumes (symbol, length)): dense, lexicographically ordered phrase ids (hash per
  phrase run, D inserts, a per-block sort for C').
- **Mark** (x, k) tracked through the segments; **overflow** (phrase > 8 bytes) checked per segment;
  a block that overflows falls back to the shipped Pass 1 (none of 16 captures).

## 5. Itemised price (x1 ms; budget 46.0)

lb prices are floors: instruction issue (4/cycle) and store (1/cycle) limits at the atlas's 10t clock
(4.881 GHz, `rand_hop_l1_32k` source), `seq_read_l1l2_byte`, `branch_miss`. est converts instruction
counts at 13.5 Ir/ns, the MTF front's measured rate (callgrind 25.7-26.5 Ir a record, `mtf_run` 1.88 ns),
and adds E-structure line fetches (0.25 lines a segment for 16 B pieces; 52.8k pieces, 0.63-0.85 MB a
block, beyond L2) at 3.0 ns (between `rand_hop_mlp_open_l2` 1.33 and `_l3` 4.45).

Instruction floors, each the fewest operations the step can be written in: a record costs 8 (load, two
extracts, position add, per-byte rank load/add/store, threshold compare) and at least one new store: 0.41
ns at 4 instructions a cycle; a part costs 21 (4 loads: part, cursor, piece end, piece value and
exit; 2 extracts; 2 for the image start C[c] + rank; 2 to clip the segment; 2 to append the byte and length;
2 for the merge test; 2 stores; 2 to advance and store the cursor; 1 overflow test; 2 loop) and every
further segment 12 (piece load, clip, append, merge test, store, advance).

| # | item | count | price | lb | est | class |
|---|---|---|---|---:|---:|---|
| 1 | A1 position+rank emit, classify, compact | 16.32M records | lb 8 instr (0.41 ns); est 4 + 12.5 Ir (1.22 ns) | 6.69 | 19.95 | PRICED lb; est UNKNOWN |
| 2 | A2 E-structure via cursors | 6.58M parts, 0.39M extra segs | lb 21/12 instr; est 36/18 Ir + 6.98M x 0.25 x 3.0 ns | 7.32 | 23.31 | PRICED lb; est UNKNOWN |
| 3 | B cursor consumption, phrase pieces to Pass 1 | 8.56M parts, 0.76M extra segs | lb 21/12 instr; est 34/18 Ir + 9.32M x 0.25 x 3.0 ns | 9.67 | 29.55 | PRICED lb; est UNKNOWN |
| 4a | E-structure traffic: 9.33M pieces x 12 B, written and read | 224 MB | 0.006 ns/B | 1.34 | in 2-3 | PRICED |
| 4b | part lists: 16.32M x 8 B, written and read (a bitmask variant avoids them, so not in lb) | 261 MB | 0.006 ns/B | 0 | in 1, 3 | PRICED |
| 5 | variable segment count (loop exits) + merges | 0.58M + 0.15M | 3.65 ns (lb: min with unrolling, 6.2) | 2.12 | 2.66 | PRICED |
| 6 | LF state: exits in every piece; D-way ThinQ streams; packed-phrase codes | 16.30M segs; 8.88M thin runs; 15.84M rows | lb 2 instr/seg; est +0.75 ns/thin run, +16 B/row x 0.02 ns/B | 1.67 | 11.73 | lb PRICED; est UNKNOWN |
| 7 | mark relocation (p suppressed in 12/16) | 8.56M parts | 2 Ir | 0 | 1.27 | UNKNOWN |
| 8 | overflow check (in 2-3); fallback blocks | 0 of 16 | | 0 | 0 | fallback rate UNKNOWN |
| | **total** | | | **28.8** | **88.5** | |

Stated-interface variant (dense lex-ordered ids): row 6 becomes hash lookups 9.17M x 1.7 ns (15.6) + D
inserts 0.737M x 8 ns (5.9) + per-block sorts 0.737M x 25 ns (18.4) + D-way streams (6.7) = 46.6, est 123.3.
With the two part lists stored, the floor is 30.4 (row 4b 1.57 ms); a bitmask variant (classification bits,
A2 and B each scanning every record) avoids that traffic but not the scans, and its est is no lower.

Not in est (UNKNOWN, either sign): spelling. Phrase visits spell 1-8 bytes where 80% of shipped visits
spell one literal; against that, the budget does not credit the 40% fewer visits' control work
(~0.4 x 14.8 ms). Net about +/-6 ms. RLE1, CRC and first touch: unchanged (same bytes, same writer), 0.
Cache pollution by about 1.4 MB a worker of new state (E-structure 0.63 MB, part lists 0.73 MB a block): UNKNOWN.

Sensitivity of est: at the issue limit (19.5 Ir/ns), L2-level line fetches and a lean LF term, 55.6 ms;
at the atlas's measured `interval_isect` (7.4 ns per L-order run x destination-band intersection, MEDIUM,
the nearest measured analogue of a segment) for every segment, about 152 ms. Every point is above 46.

## 6. State bookkeeping (what the shipped code does not produce or consume)

| state | produced | consumed | charged |
|---|---|---|---|
| per-record row position and byte rank (image start) | front + A1, every record | A2, B | rows 1, 4 |
| classification and two compacted part lists (identifies the subset on the whole set) | A1, every record | A2 (6.58M), B (8.56M) | rows 1, 4 |
| E-structure: 9.33M position-indexed pieces (end, E, exit) | A2 | per-byte cursors, 16.30M segment reads | rows 2, 3, 4 |
| 256 cursors + bucket-start piece index | A2, B | A2, B | rows 2, 3 |
| exits (LF_R) or dense lex ids + D-phrase dictionary | A2, B | Pass 1, strips, wiring | row 6 |
| ThinQ over ~4-5k phrase symbols; Strip/Tile/Band symbol widened; packed-phrase codes | Pass 1, seal, wire | chase, spelling | row 6 (+ spelling UNKNOWN) |
| mark (x, k) and the wrap of k bytes | A2/B | the tour's start and end | row 7 |
| overflow flag and fallback | every segment | block control | rows 2-3, 8 |

bookkeeping_ms = est less the selection compare (2.4 ms) and the phrase-run hand-off (1.4 ms) = 84.7 ms.
Identifying the suppressed rows is a compare a record; routing their bytes into the right phrases is an LF
evaluation at interval granularity over the whole column, and that is nearly the whole cost.

## 7. Per-unit work against the shipped kernel

Shipped Pass 1 (`construct_first_slot8`, callgrind.md): 28.0 / 23.2 / 25.0 Ir and 0.109 / 0.053 / 0.074
simulated mispredicts a record (b1 / b51 / b379), 17.6 / 14.6 / 14.3 Ir a visit. The translator (est
model): 835M Ir x1 = 51.2 Ir a record = 31.4 Ir a shipped visit, 0.045 mispredicts a record, plus E-structure
line traffic Pass 1 does not have. Ratio: about 2.0x Pass 1's instructions a record (0.6x the whole
`construct_capped`, Pass 1 to wiring, 40.5-64.2 Ir a visit); mispredicts about 0.6x, only because the
classification is branch-free (a branch adds 0.4 a record). The ratio is structural: per run the translator
re-reads and classifies the record after the front, then evaluates LF at interval granularity (1.076
segments, each a dependent cursor -> piece load and a piece store into a 0.6-0.85 MB structure), then hands a
piece to Pass 1; Pass 1 itself does one per-byte slot update and one 32 B store.

## 8. Budget check

46.0 is reproduced as 0.394 x (pass1 + arena + eliminate + seal + wire + chase) - 10.58 = 46.05. It credits
the chase at the stale 42.644 ms; the shipped twelve-lane chase is about 29.2 (prices.md correction), an
over-credit of 5.3 ms: corrected budget 40.7. At the captures' own reductions the credit moves by +1.4 (x1
40.4%) or -3.3 (dev 37.1%). Finalist bar 0.8 x budget: 36.8 (32.6 corrected); est is 2.4x it.

K=2 (split 0x34): rows kept 0.828 -> budget 0.172 x 143.74 - 10.58 = 14.1 ms; chains have one step, so A2
disappears, but A1 (6.69) + B over 10.53M tier-2 retained parts and 0.49M extra segments (11.63) give a
PRICED lb of 18.3 (19.9 with stored part lists) > 14.1: pruned by bound. K=8: budget 33.1, segments 1.065 a
run, lb about 28.5 and est about 85 (as identity): no better.

## 9. Evidence classes

- PROVED: the phrase-LF identity and the relocated-mark decode on the exhaustive small suite (4,476 blocks,
  0 mismatches). No Lean theorem covers the body.
- PRICED: all counts (captures, x1 aggregates); lb terms (floors x counts); mispredict counts x
  `branch_miss`; state traffic at `seq_read_l1l2_byte`.
- UNKNOWN: the est conversions (13.5 Ir/ns, 3.0 ns a line), the LF-state and Pass 1 alphabet surcharges,
  spelling, cache pollution, fallback rate off-corpus, x1 233-block ratios (from 8 blocks; dev is 5.7% more
  segments a run).

Next action: none for this body. For the screen: a body that suppresses rows before Pass 1 must be charged
one post-front pass over every record, >= 1.08 interval segments a run of LF evaluation with a
position-indexed E-structure, the LF/symbol state of the new alphabet and mark relocation, before any build.

## Replay (build-free, about 20 s)

R1: `python3 -I c3_witness.py x1` (counts, LF_R identity), `... all --decode` (exact text on 16 blocks),
`... x1 --force-p` (the counterexample). R2: `python3 -I c3_exhaust.py`. R3: `python3 -I c3_price.py`.
The scripts below are the ones run (repository root as working directory not required: absolute paths).

```python
# c3_witness.py
"""Ordered phrase column, identity tiers (suppress y iff L[y] < F[y]). Args: [x1|dev|all] [--force-p] [--decode]."""
import sys, collections, numpy as np
sys.path.insert(0, "/home/user/mibz2/research/explorations/paid-inversion-climb/captures")
from load import blocks, load
sel = sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith('-') else 'x1'
FORCE, DECODE = '--force-p' in sys.argv, '--decode' in sys.argv
agg = collections.Counter()
for b in blocks():
    if sel != 'all' and b[0] != sel: continue
    B = load(b); L = np.asarray(B.L).astype(np.int64); n, p = B.n, B.p
    cnt = np.bincount(L, minlength=256); C = np.concatenate([[0], np.cumsum(cnt)]); F = np.repeat(np.arange(256), cnt)
    psi = np.asarray(B.psi).astype(np.int64); LF = np.empty(n, np.int64); LF[psi] = np.arange(n)
    supp = L < F
    p_supp = bool(supp[p])
    if FORCE: supp[p] = False
    k = supp.astype(np.int64)
    cut = np.flatnonzero((L[1:] != L[:-1]) | (k[1:] != k[:-1])) + 1
    ps = np.concatenate([[0], cut]).tolist(); pe = cut.tolist() + [n]
    runsL = 1 + int((L[1:] != L[:-1]).sum())
    rank = [0] * 256; parts = []
    for a, z in zip(ps, pe):
        c = int(L[a]); parts.append((c, a, z - a, bool(supp[a]), int(C[c]) + rank[c])); rank[c] += z - a
    Eend, Eval = [], []
    def emit(end, v):
        if Eval and Eval[-1] == v: Eend[-1] = end
        else: Eend.append(end); Eval.append(v)
    def first_piece(r):
        lo, hi = 0, len(Eend)
        while lo < hi:
            mid = (lo + hi) // 2
            if Eend[mid] <= r: lo = mid + 1
            else: hi = mid
        return lo
    def walk(i0, w, c, out):
        kk = first_piece(i0); pos = i0; seg = 0
        while pos < i0 + w:
            e = min(Eend[kk], i0 + w); out(pos - i0, e - pos, Eval[kk] + (c,)); seg += 1; pos = e
            if Eend[kk] <= i0 + w: kk += 1
        return seg
    st = collections.Counter(); ahead = 0
    for c, a, w, s, i0 in parts:                                  # Pass A
        if not s: emit(a + w, ()); st['ret'] += 1; ahead += (i0 + w > a); continue
        st['supp'] += 1; assert i0 + w <= a
        sg = walk(i0, w, c, lambda off, ln, v, a=a: emit(a + off + ln, v)); st['Aseg'] += sg; st['Amulti'] += sg > 1
    col = []
    def put(off, ln, v):
        if col and col[-1][0] == v: col[-1][1] += ln
        else: col.append([v, ln])
    for c, a, w, s, i0 in parts:                                  # Pass B
        if s: continue
        sg = walk(i0, w, c, put); st['Bseg'] += sg; st['Bmulti'] += sg > 1
    widths = np.array([x for _, x in col]); thin2 = int(widths[widths <= 16].sum())
    phr = [v for v, ln in col for _ in range(ln)]
    uniq = sorted(set(phr)); rk = {v: i for i, v in enumerate(uniq)}
    sym = np.array([rk[v] for v in phr]); C2 = np.concatenate([[0], np.cumsum(np.bincount(sym, minlength=len(uniq)))])
    o = np.argsort(sym, kind='stable'); r2 = np.empty(len(sym), np.int64); r2[o] = np.arange(len(sym)) - C2[sym[o]]
    LFR = C2[sym] + r2
    R = np.flatnonzero(~supp); Rid = -np.ones(n, np.int64); Rid[R] = np.arange(len(R))
    z = LF[R].copy()
    for _ in range(300):
        q = supp[z]
        if not q.any(): break
        z[q] = LF[z[q]]
    bad = int((Rid[z] != LFR).sum())
    dec = ''
    if DECODE and not FORCE:
        if not supp[p]: x, kk = p, 0
        else:
            x = None
            for xi in R[(LF[R] >= 0)].tolist():
                y, kk2 = int(LF[xi]), 1
                while supp[y]:
                    if y == p: x, kk = xi, kk2
                    y, kk2 = int(LF[y]), kk2 + 1
                if x is not None: break
        out, r = [], int(Rid[x])
        while True:
            out.append(phr[r]); r = int(LFR[r])
            if r == Rid[x]: break
        s_ = bytes(bt for w_ in reversed(out) for bt in w_); t = np.asarray(B.text).tobytes()
        dec = ' decode_exact=%s (mark offset %d)' % (s_ == t[kk:] + t[:kk], kk)
    m = int(np.asarray(B.thin).sum())
    print(b, 'p_rule_suppressed=%s LF_R_mismatch_rows=%d D=%d maxlen=%d m2/m=%.3f%s' % (
        p_supp, bad, len(uniq), max(len(v) for v in uniq), thin2 / m, dec))
    agg.update(runsL=runsL, n=n, supp_rows=int(supp.sum()), parts=len(parts), Ep=len(Eend), col=len(col), D=len(uniq),
               m=m, m2=thin2, ahead=ahead, bad=bad, thick2=int((widths > 16).sum()), **st)
r = agg['runsL']
print('per maximal run:', {k: round(agg[k] / r, 4) for k in ('parts', 'supp', 'ret', 'Aseg', 'Bseg', 'Amulti', 'Bmulti', 'Ep', 'col', 'thick2', 'D')})
print('suppressed rows %.4f of n; m2/m %.4f; retained parts with image ahead %.4f; LF_R mismatched rows %d' % (
    agg['supp_rows'] / agg['n'], agg['m2'] / agg['m'], agg['ahead'] / agg['ret'], agg['bad']))
```

```python
# c3_exhaust.py  (prints: blocks 4476 LF_R mismatches 0 decode mismatches 0)
import sys
sys.path.insert(0, "/home/user/mibz2/research/explorations/bulk-operation-synthesis")
import blocks as BL
bad1 = bad2 = tot = 0
for b in BL.exhaustive_suite():
    L = [c for c, w in b.runs for _ in range(w)]; n = len(L); p = b.primary
    psi = sorted(range(n), key=lambda i: (L[i], i)); LF = [0] * n
    for j, i in enumerate(psi): LF[i] = j
    F = [L[i] for i in psi]; supp = [L[y] < F[y] for y in range(n)]
    R = [y for y in range(n) if not supp[y]]; Rid = {y: i for i, y in enumerate(R)}
    phr, chase = [], []
    for x in R:
        bs = [L[x]]; y = LF[x]
        while supp[y]: bs.append(L[y]); y = LF[y]
        phr.append(tuple(bs[::-1])); chase.append(Rid[y])
    rk = {w: i for i, w in enumerate(sorted(set(phr)))}; sym = [rk[w] for w in phr]
    cnt = [0] * len(rk)
    for s in sym: cnt[s] += 1
    Cs = [0]
    for c in cnt: Cs.append(Cs[-1] + c)
    seen = [0] * len(rk); LFR = []
    for s in sym: LFR.append(Cs[s] + seen[s]); seen[s] += 1
    tot += 1
    if LFR != chase: bad1 += 1; continue
    psiR = [0] * len(R)
    for i, j in enumerate(LFR): psiR[j] = i
    if not supp[p]: x, k = p, 0
    else:
        x = None
        for xi in R:
            y = LF[xi]; kk = 1
            while supp[y]:
                if y == p: x, k = xi, kk
                y = LF[y]; kk += 1
    out = list(phr[Rid[x]][len(phr[Rid[x]]) - k:]) if k else []
    r = Rid[x]
    while len(out) < n: r = psiR[r]; out.extend(phr[r])
    ref, t = [], p
    for _ in range(n): t = psi[t]; ref.append(L[t])
    bad2 += out[:n] != ref
print('blocks', tot, 'LF_R mismatches', bad1, 'decode mismatches', bad2)
```

```python
# c3_price.py  (prints lb 28.8 (30.4 with stored part lists), est 88.5, dense-id est 123.3, bookkeeping 84.7)
REC = 16_320_934; RMAX = 15.14e6; M = 26_567_581
r = dict(supp=0.4348, ret=0.5652, Aseg=0.4609, Bseg=0.6153, Ep=0.6162, col=0.6055, Amulti=0.0127,
         Bmulti=0.0257, D=0.0487, thick2=0.0193)
X = {k: v * RMAX for k, v in r.items()}
X['Aextra'] = X['Aseg'] - X['supp']; X['Bextra'] = X['Bseg'] - X['ret']; X['merge'] = X['Bseg'] - X['col']
X['thinrun2'] = X['col'] - X['thick2']; X['multi'] = X['Amulti'] + X['Bmulti']; m2 = 0.5963 * M
GHZ = 4.881; ISSUE = 4 * GHZ; STORE = GHZ; EST = 13.5; MISS = 3.65; B = 0.006
ms = lambda ns: ns / 1e6
lb = [ms(REC * max(8 / ISSUE, 2 / STORE)), ms(X['supp'] * 21 / ISSUE + X['Aextra'] * 12 / ISSUE),
      ms(X['ret'] * 21 / ISSUE + X['Bextra'] * 12 / ISSUE), ms(X['Ep'] * 24 * B),
      ms(min(X['multi'] * MISS, RMAX * 8 / ISSUE)),
      ms(min((X['Aseg'] + X['Bseg']) * 2 / ISSUE, X['col'] / ISSUE + X['D'] * MISS + X['D'] * 2.9))]
est = [ms(REC * 16.5 / EST), ms((X['supp'] * 36 + X['Aextra'] * 18) / EST + X['Aseg'] * 0.25 * 3.0),
       ms((X['ret'] * 34 + X['Bextra'] * 18) / EST + X['Bseg'] * 0.25 * 3.0), ms((X['multi'] + X['merge']) * MISS),
       ms(X['thinrun2'] * 0.75 + m2 * 16 * 0.02), ms(X['ret'] * 2 / EST)]
dense = ms(X['col'] * 1.7 + X['D'] * 8 + X['D'] * 25 + X['thinrun2'] * 0.75)
print('lb', [round(v, 2) for v in lb], round(sum(lb), 1), 'with stored part lists', round(sum(lb) + ms(REC * 16 * B), 1))
print('est', [round(v, 2) for v in est], round(sum(est), 1))
print('dense-id est', round(sum(est) - est[4] + dense, 1),
      'bookkeeping', round(sum(est) - ms(REC * 2 / EST) - ms(X['col'] * 2 / EST), 1))
```
