# C1 — blind price: twin-strand copy inside the twelve-lane chase (root Links->Output)

**Verdict: PRUNE.** I estimate the body costs 19.7 ms more than the shipped stages. To pay for itself it
would have to cost 10.58 ms less.

| quantity (x1 CPU ms; 233 Open Wikidata blocks, 10t_direct, 0.5.35) | value |
|---|---:|
| root budget (Links->Output) | **159.89** |
| body total, estimate (`est_ms`) | **190.19** |
| body total, lower bound (`lb_ms`, every generous assumption at once) | **150.78** |
| bookkeeping inside the estimate (state the shipped code does not keep) | **29.44** (lower bound 8.37) |
| gross saving: estimate / most generous | 11.23 / 28.82 |
| room left for every added cost (gross saving minus the 10.58 bar): estimate / most generous | 0.65 / 18.24 |
| lower bound with the atlas's per-word spelling prices instead of the cost-map attribution | 160.68 |
| ... and with the corrected hop price (1.10 ns, not the stale 1.605) | 163.90 |
| ... and with the PMU visit-work reading (0.557 ns a visit) | 168.10 |
| corrected basis (chase 29.2, not 42.644): shipped 157.03, effective budget 146.45, body estimate | 176.74 |

**Blindness.** I priced the body only from the allowed inputs: synth/README.md, synth/tools.py, captures/,
vocab/prices.md, research/cost-map results and the shipped source at /home/user/scratch/pic/base/src. I
opened no prior-outcome record. The relayed user request quoted the headline of #4010's outcome (71.7 ms of
bookkeeping against 17.6 ms allowed). I did not use those figures, and my own numbers are different: 29.4 ms
of bookkeeping against 0.65 ms of room at the estimated saving, or 18.2 ms at the most generous saving. While
this pricing was in progress, prices.md gained a section of corrections from the completed map. Section 8
checks my numbers against it; nothing in it concerns this body.

## 1. The body as an exact decoder (the cheapest realisation I found)

**Shipped code.** `Program::record` calls `Arena::chase_pages`, which calls
`run_out_u16_const_bits::<17|18, 12>` (open/out_tail_tour.rs:1606).
- 96 anchor ranks, `at[i] = (root + i*m/96) % m`, hold sentinels.
- Twelve lanes chase in 32-step quanta, in step-major lockstep.
- Each step stores `code = x >> BITS` into a stack batch, then loads `links[x & mask]`.
- The batches are written to a u16 page tape, and `trace_cycle` puts the 96 segments in order.

`Program::emit` spells the pages in output order. `spell_inline_long_body` does one u16 code load, one width
load and one 16 B slot store per code, and takes the LONG branch for long words. The CRC is folded over each
32 KiB tile while it is still in cache.

**Body D1.** Every step below is needed either for exactness or for the saving to exist.
1. **P, a bitset of twin pairs.** P[x] = (links[x+1] == links[x] + 1) on the RLE1-edited links: same code, and
   the target one higher. It takes one sequential SIMD pass before the anchors are planted. Bits that touch
   an anchor are cleared, so a copy never crosses a segment end.
2. **A stepped mark, written in place.** At each chased visit of rank x, links[x] becomes a reserved mark code
   plus the visit's log slot. The store goes to the line the step has just loaded, so no new line is touched
   (a separate rank-to-position scatter would touch one). But every links line gets dirtied. Safety
   (`e & mask < m` on every entry) requires the slot bits to stay below m. That bounds the encoding, and the
   block falls back when the bound cannot hold. Mark codes must also never reach spelling.
3. **A rank log in tour order, per segment.** At each chased visit, the log records the rank plus its two twin
   bits (P[x-1], P[x]). It goes through a per-lane stack batch, as the codes do.
4. **Neighbour probes at every chased visit.**
   - The step reads links[x-1] and links[x+1]. Both are in the same 64 B line as links[x], except 2/16 of the
     time.
   - It tests whether each is marked, and reads the P bits.
   - candidate = (P[x-1] & marked(x-1)) | (P[x] & marked(x+1)), followed by one branch.
5. **The copy.** On a candidate whose source s0 = x±1 sits at slot t0:
   - A SIMD scan of the source's log runs from t0 while the twin bit toward the copier is set and the entry
     is below the source segment's fill level. The source must already have been chased.
   - The scan gives the length j. The resume rank is log[t0+j] ∓ 1, and the next state is links[resume]: the
     one link read a copy keeps.
   - A token (marker, t0, j) goes into the lane's tape at its cursor, so a quantum's fill becomes variable.
   - A copy with j = 1 saves no link read. These are 40% of hits in the census below.
6. **Emit, still in output order.**
   - If the token's source segment has already been spelled, the token becomes a byte copy. The source byte
     offset comes from a byte offset recorded every 32 slots plus a re-sum of up to 31 widths; the end offset
     is found the same way.
   - Otherwise the token's j codes are spelled from the source's tape slice. That is exact but saves no
     spelling.
   - The output is written in order, so the tile CRC, RLE1 (carried in the codes), first touch and stores
     are unchanged. All floors (61.28) are charged in full, inside the 127.829 of spell+check.

**Why it is exact.** P[y] means code(y+1) = code(y) and target(y+1) = target(y) + 1. So the strand from y emits
the same word as the strand from y+1 and lands one rank below it. By induction along the stretch, every copied
word equals the source's word. census.py asserts s_{i+1} = y_{i+1} + d at every copied step, and the assertion
held on all 16 capture blocks. This is an argument plus a capture check, not PROVED in the README's sense.
census.py compares pre-RLE1 words; the decoder's test on its own edited links is exact by the same argument,
but the counts may differ slightly.

**Realisations I rejected, each dearer:**
- A separate rank-to-position array: one more random line per chased visit.
- u64 links: doubles the chase's footprint.
- Following the source's links during the scan: one hop per copied visit, so no saving.
- A byte-offset log written at every spelled visit.
- Deferring the gap fill: needs a CRC combine.

Emitting the segments out of order ("E4": per-segment byte lengths during the chase, then a topological emit)
appears only in the lower bound. It recovers the spelling saving on copies whose source comes later in the
output.

## 2. Counts (x1)

**Given facts.**
- m = 26,567,581.
- Chased visits V_c = 74.4% of m = 19,766,280; copied V_k = 6,801,301.
- Copies K = 417,288, averaging 16.3 visits and 106.5 B.
- Link reads saved = V_k − K = 6,384,013 (24.0% of m), because a copy of j visits saves j − 1 reads. This
  matches the given 76.0% of link reads remaining.
- 44,441,545 bytes copied; 17,782,360 twin tests; 10.1M twin pairs among 26.6M adjacent pairs.

**My own census on the captures** (census.py; 8 x1 blocks, 1.12M visits; only chased ranks are sources; copies
counted when j ≥ 2):

| quantity | my census | given |
|---|---:|---:|
| copies, share of m | 1.61% | 1.57% |
| stepped-neighbour tests, per m | 0.63 | 0.669 |
| bytes copied, share of n | 19.6% | 21.2% |
| copied visits, share of m | 20.8% at the sample's twin fraction 0.328 | 25.6% at 0.379 |

An m-weighted fit at twin fraction 0.379 gives 25.2% (counting j = 1). The other rule (copied ranks also
serve as sources) over-counts: 26.4% at 0.328.

**Ratios carried to x1:**
- 73.5% of copies have their source earlier in output order (74.0% of copied visits, 72.2% of bytes).
- Long words are 4.8% of copied visits (4.5% where the source is earlier).
- There are 1.67 copy decisions and 1.80 scans per copy.
- 12.9% of chased visits have a neighbour on another line.
- Distinct-dev blocks: 0.64 earlier-source share, 1.54 decisions a copy, 9.2 visits a copy.

**LRU model** (lru.py): LRU stack distance over 64 B lines, with capacities L1 448 and L2 3584 lines, priced
with the measured interleaved-hop prices and scaled to the shipped 1.10 ns hop (scale 0.399).
- A skipped hop costs **0.753** of an average hop, because the twin strand touched the same lines recently.
- The hops that remain cost 2.3% more, because the log and the probes pollute the cache.

## 3. Shipped per-unit work, and the body's ratio to it

**Shipped**, from callgrind.md:
- The chase runs 8.4-9.9 instructions and 0.015-0.021 simulated mispredicts a visit. At 1.10 ns a hop that is
  5.37 cycles at 4.88 GHz, or IPC 1.7: the chase is bound by memory, not issue.
- Emit runs 16-20 instructions and about 0.07-0.14 mispredicts a visit.

**Body, per chased visit**, the extra instructions:

| work | instructions |
|---|---:|
| keep the rank | 1 |
| two neighbour loads | 2 |
| two mark tests | 2-4 |
| P bits | 3-4 |
| candidate and branch | 3-4 |
| compose and store the mark | 2 |
| log entry | 2 |
| cursor | 1 |
| bounds check | 1 |
| **total** | **+13 (lean) to +19 (scalar)** |

- That gives 22-28 instructions a chased visit: **2.4-3.1 times** the shipped chase (2.7 times in the estimate).
- Mispredicts rise to about **0.074** a chased visit, about **4 times** the shipped rate. The extra comes from
  decisions (+0.035), scan exits (+0.008) and variable quanta (+0.013).

**Per copied visit**, the body does about 0.7 instructions of SIMD scan and 0.21 log-line reads. It avoids a hop
(9.2 instructions) and a spelling (about 14).

**Per copy**, it adds about 127 instructions (15 for scan setup, 100 to locate the source in emit, 12 for the
memcpy) and 2.5-3.5 mispredicts (decision, scan exit, token, memcpy exit).

**Why the ratio is so high.** The mark, the log entry and the neighbour test have to be produced at every chased
visit. A visit cannot know whether a later neighbour will copy from it. The saving falls only on the 25.6% of
visits that are copied.

## 4. Itemised price (x1 CPU ms; negative = saving)

Reproduce the table with `python3 price.py` (appendix). One instruction costs 1/(3.2 × 4.88 GHz) = 0.064 ns in
the estimate and 0.051 ns at the 4-wide issue bound in the lower bound.

| item | class | count | est ns | est ms | lb ns | lb ms |
|---|---|---:|---:|---:|---:|---:|
| S1 chase hops skipped (est 1.10 × 0.753; lb stage price 1.605, no discount) | PRICED (discount from the model) | 6,384,013 | −0.828 | −5.29 | −1.605 | −10.25 |
| S2 tape code writes skipped (2 B) | PRICED | 6,801,301 | −0.040 | −0.27 | −0.100 | −0.68 |
| S3 spelling skipped (est: 5.03M earlier-source visits, 224k LONG × 14.11 + 4.81M short × 0.52; lb: all copied visits at the cost-map 2.74 less 6.53 B × 0.017) | PRICED est / UNKNOWN lb | 6,801,301 | −0.834 | −5.67 | −2.631 | −17.89 |
| X1 memcpy of copied bytes (est: 307k copies × (12 instr + 0.5 miss + L3 source lines for 15%) + 32.1M B × 0.017; lb: 44.4M B × 0.017) | PRICED | 44,441,545 B | 0.034 | 1.50 | 0.017 | 0.76 |
| B1 per chased visit: +16 instructions at IPC 3.2 over a 5.37-cycle memory bound (lb: +15 including E4's byte lengths, at IPC 4) | UNKNOWN est / PRICED lb | 19,766,280 | 0.514 | 10.15 | 0.140 | 2.76 |
| B2 neighbour probes on another line, twin pairs only (0.379 × 0.129 × V_c), at the scaled model price (lb: L1) | PRICED | 966,393 | 1.238 | 1.20 | 0.267 | 0.26 |
| B3 rank-log writes: one cold line per 16 chased visits (lb: 4 B × 0.006) | PRICED | 19,766,280 | 0.111 | 2.19 | 0.024 | 0.47 |
| B4 dirty links lines written back after the marks (55.7% of hops miss L2) | UNKNOWN | 14,798,143 | 0.100 | 1.48 | 0 | 0 |
| B5 building P: a pass over 106 MB of links | PRICED | 26,567,581 | 0.075 | 2.00 | 0.024 | 0.64 |
| B6 remaining hops dearer: model +2.3%, plus P's footprint in L1 | UNKNOWN (model) | 26,567,581 | 0.038 | 1.02 | 0 | 0 |
| B7 copy-decision mispredicts (est 1.67 a copy; lb 1 a copy) | PRICED | 417,288 | 6.088 | 2.54 | 3.650 | 1.52 |
| B8 scans: 1.80 a copy × 15 instructions, 0.7 instructions a copied visit, 0.2 exit mispredicts a scan, 0.21 log lines a copied visit × 1.13 ns | PRICED | 417,288 | 7.652 | 3.19 | 2.867 | 1.20 |
| B9 lane quanta of variable fill (71% of lane-quanta hold a copy) × 0.6 miss | UNKNOWN | 438,564 | 2.190 | 0.96 | 0 | 0 |
| B10 fallback check: reject mark codes in batches | PRICED | 19,766,280 | 0.006 | 0.13 | 0.003 | 0.05 |
| B11 emit: record the byte offset every 32 slots | PRICED | 830,237 | 0.482 | 0.40 | 0.048 | 0.04 |
| B12 emit: copy-token recognition mispredict (lb half) | PRICED | 417,288 | 3.650 | 1.52 | 1.825 | 0.76 |
| B13 emit: source byte offset (73.5% × 100 instructions; lb all × 31 at IPC 4) | PRICED | 417,288 | 4.705 | 1.96 | 1.588 | 0.66 |
| B14 emit: later-source tokens spelled from the source tape (26.5% × (40 instructions + miss)) | PRICED | 417,288 | 1.648 | 0.69 | 0 | 0 |
| **total, starting from 170.473 (chase 42.644 + spell+check 127.829)** | | | | **190.19** | | **150.78** |

## 5. State bookkeeping: what the decoder must produce and consume beyond the shipped code

| state | produced | consumed |
|---|---|---|
| stepped mark carrying the log slot (in links[x]) | 19.77M chased visits; dirties every links line | 39.5M neighbour reads (both sides of every chased visit). 0.97M of them fall on another line among twin pairs; the given 17.78M twin tests are a subset |
| twin bitset P (m bits) | once per block, 26.6M ranks | 2 per chased visit, 1 per scanned visit, and the anchors |
| rank log (rank + 2 twin bits, tour order) | 19.77M chased visits (79 MB) | scans: 6.8M copied visits plus 0.75M scan starts; resumes |
| segment fill levels | every chased visit (the cursor) | every scan, to stop at the source's unchased frontier |
| copy tokens (marker, source slot, length) | 417k, in the tape | emit: a mispredict, then the segment-order check |
| byte offset every 32 slots, plus re-sum | 0.83M stores | 307k byte copies (73.5%); the other 110k are spelled from the source tape |
| lane cursors and variable quantum fill | every step | the page-tape write at each quantum end |
| fallback detection | marks never spelled, idx < m, `taken` counting copy lengths, sentinels never marked | every batch |

**The rule applied.** The work that identifies the copyable subset is charged on the whole set of chased visits,
not on the 25.6% that are copied: B1-B4, B6, B9 and B10 come to 17.1 ms, or 0.87 ns per chased visit. B5
adds a 2.0 ms pass over every rank.

## 6. Verdict and robustness

- **The estimate is above the budget.** 190.19 against 159.89. The estimated gross saving (11.23) clears the bar
  by only 0.65 ms, and the memcpy alone (1.50) costs more than that.
- **Each half of the lower bound fails on its own:**
  - generous savings with estimated costs: 172.6;
  - estimated savings with lower-bound costs: 168.4.
- **The lower bound (150.78) passes only when every one of these holds at once:**
  - every skipped hop is credited at the stale stage price, with no cache-hot discount;
  - spelling is attributed the cost-map way. Its 2.74 ns a visit includes output-byte time that a copy still
    pays, which prices.md correction 1 flags as an overstatement and the completed-map section repeats.
  - the bookkeeping overlaps perfectly at IPC 4;
  - the reordered emit (E4) costs nothing.
- **Under any other spelling attribution the lower bound exceeds the budget:** 160.68 with the atlas's per-word
  prices, 163.90 with the corrected hop as well, 168.10 with the PMU reading of visit work.
- **What would have to change.** At the estimated saving, bookkeeping could cost at most 0.03 ns per chased
  visit; even at the most generous saving, at most 0.64 ns. My estimate is 0.87 ns per chased visit for the
  identification state alone. Even with B1 set to zero, the estimate is 180.0.

## 7. Evidence classes

- **PROVED: nothing.** Exactness rests on the definitional argument and a check on 16 capture blocks.
- **PRICED:**
  - counts: the given census, my capture census and the LRU levels;
  - items S1-S2, S3 (estimate), X1, B2, B3, B5, B7, B8 and B10-B14, priced with the atlas prices
    (`branch_miss`, `word_copy_le16`, `word_copy_long_exit`, `word_copy_chunk32_byte`, `seq_read_l1l2_byte`,
    the interleaved-hop prices) and the 4-wide issue bound used in the lower bound.
- **UNKNOWN:**
  - B1 estimate. It assumes IPC 3.2; the range is about 4-21 ms. 21.4 ms is what the completed map's
    construction IPC of 2.37 gives.
  - B4, B6 (model) and B9.
  - The model's 0.753 cache-hot discount on skipped hops.
  - The spelling attribution: cost-map 2.74, atlas per-word, PMU 0.557 ns a visit.
  - The derived 1.10 ns hop.
  - Twin counts on edited codes.
  - The cost of a mispredict inside the 12-lane interleaved window, which could exceed 3.65 ns.

## 8. Cross-check against the prices.md section appended during this pricing

- **Saving per copied visit.** The completed map's per-removed-visit value, minus wiring (the links are still
  built): 1.10 × (j−1)/j + 0.557 + record 0.22, about 1.82 ns. Over V_k that is about 12.4 ms gross, against my
  estimate of 11.23. It does not change the verdict.
- **Spelling at the DRAM write price** (129.9 against 127.8 ms) rules out the cost-map attribution that my
  generous lower bound used. On the remaining attributions the body is pruned on a lower bound (160.7-168.1).
- **Construction IPC 2.37** would put B1 at 21.4 ms. My 10.15 is the generous choice.

## 9. Calibration notes for the price screen

1. **Credit a skip at the price of the unit actually skipped.** The hops this body skips are the cache-hot
   ones, at 0.75 times an average hop.
2. **A copy saves visit work only.** The bytes are still written into the same fresh output.
3. **Charge identification on the whole set.** Exactness state (mark, rank log, both neighbour probes) is
   produced on all 74.4% of visits that are chased, and consumed at every probe.
4. **Count hits that save nothing.** 40% of hits stop after one visit; they pay the decision and the scan
   without saving a link read.
5. **Output order is not chase order.** 26.5% of copies have their source later in the output, so they need
   either a reordered emit or spelling from the source tape.
6. **The phantom winner.** A screen that credits 24.0% of the chase stage (10.23) and 25.6% of spell+check
   (32.72), with no bookkeeping, prices the body at 127.5 ms: a false pass by 32 ms.

## 10. Witness and replay

Inputs:
- the captures named in captures/MANIFEST.json (`/home/user/scratch/pic/captures`, decoder 10ffe9de12b6);
- prices from `tools.atlas()` and vocab/prices.md.

Python 3 with numpy only. Save the four appendix scripts in one directory. census.py writes its JSON to
`/tmp/claude-0/s/467982003294/scratchpad/c1/`: create that directory or edit the path. For lru.py, run the
blocks in parallel; each takes about 2 minutes.
```
python3 census.py x1 A longer       # -> census-x1-A-longer.json (the body's census, chased-only sources)
python3 census.py dev A longer      # robustness on distinct-dev
for b in 1 51 106 160 216 270 325 379; do python3 lru.py x1 $b >> lru-x1.jsonl & done; wait
python3 lru_agg.py lru-x1.jsonl     # skipped-hop discount 0.753, scale 0.399, probe and log-line prices
python3 price.py                    # the table in section 4 and the conditional lower bounds
```

Key outputs (8 x1 blocks):
- j ≥ 2: copies 0.01611 m, visits a copy 12.91, earlier-source share 0.7347 (visits 0.7404), long-word share
  0.0482, 1.668 decisions and 1.803 scans per copy;
- LRU: skipped-hop model price 2.077 against an average of 2.757 model ns.

The scripts follow, so they survive the loss of the scratch directory.

## Appendix A: census.py
```python
"""C1 calibration: reproduce the twin-copy census on the capture blocks (build-free, numpy only).

Model of the body: the shipped twelve-lane chase (N=96 rank anchors, L=12 lanes, 32-step quanta,
step-major lockstep); at each chased visit of rank x, a neighbour x+d (d=+1,-1) that is (a) a twin
(same word, target(x+d) = target(x)+d) and (b) already chased by the lanes is a copy source; the copy
runs while every step is a twin step and the source rank is chased; the lane resumes at the first
non-twin rank (one link read).  Variant A: copied ranks are not sources; variant B: they are.
"""
import sys
import json
import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/explorations/paid-inversion-climb/captures")
from load import blocks, load  # noqa: E402

N, L, Q = 96, 12, 32


def build(B):
    thin = np.asarray(B.thin)
    S = np.asarray(B.S, dtype=np.int64)
    off = np.asarray(B.off, dtype=np.int64)
    wl = np.asarray(B.wlen, dtype=np.int64)
    text = np.asarray(B.text).tobytes()
    n = B.n
    m = len(S)
    rank = np.cumsum(thin) - 1
    src = rank[S]
    tgt = np.roll(src, -1)
    ids = {}
    code_i = np.empty(m, dtype=np.int64)
    for i in range(m):
        a, l = int(off[i]), int(wl[i])
        if a + l <= n:
            w = text[a:a + l]
        else:
            w = text[a:] + text[:a + l - n]
        code_i[i] = ids.setdefault(w, len(ids))
    code_r = np.empty(m, dtype=np.int64)
    tgt_r = np.empty(m, dtype=np.int64)
    wl_r = np.empty(m, dtype=np.int64)
    ipos = np.empty(m, dtype=np.int64)
    code_r[src] = code_i
    tgt_r[src] = tgt
    wl_r[src] = wl
    ipos[src] = np.arange(m)
    root = int(src[0])
    offr = np.empty(m, dtype=np.int64)
    offr[src] = off
    return dict(m=m, n=n, code=code_r, tgt=tgt_r, wl=wl_r, ipos=ipos, root=root, ndict=len(ids), offr=offr)


def simulate(D, variant="A", prefer="longer"):
    m, code, tgt, wl, ipos, root = D["m"], D["code"], D["tgt"], D["wl"], D["ipos"], D["root"]
    at = [(root + i * m // N) % m for i in range(N)]
    isanchor = np.zeros(m, dtype=bool)
    isanchor[at] = True
    P = np.zeros(m, dtype=bool)  # P[x]: (x, x+1) twin pair, as the decoder's own links show it
    P[:-1] = (code[:-1] == code[1:]) & (tgt[1:] == tgt[:-1] + 1)
    raw_twins = int(P.sum())
    # anchors carry sentinels during the chase: no twin pair touches an anchor
    for a in at:
        P[a] = False
        if a > 0:
            P[a - 1] = False
    Pl = P.tolist()
    tgtl = tgt.tolist()
    wll = wl.tolist()
    anch = isanchor.tolist()
    stepped = [False] * m   # chased by the lanes (a copy source when twin)
    chased_at = [-1] * m    # global step index of the chase (for timing stats)
    owner = list(range(L))
    cur = [at[k] for k in range(L)]
    first = [True] * L
    done = [False] * L
    nxt = L
    complete = 0
    c = dict(chased=0, copies=0, copied=0, copied_bytes=0, copied_long=0, copied_lit=0,
             copied_long_bytes=0, probes_stepped=0, probes_pair=0, visits_any_stepped_nb=0,
             visits_any_twin_nb=0, twin_hits=0, both_candidates=0, src_earlier_out=0,
             src_same_seg=0, copy_seg_end=0, copy_stop_twin=0, copy_stop_unstepped=0,
             chased_long=0, chased_lit=0, chased_bytes=0, resume_reads=0, scan_steps=0)
    jlist = []
    dist = []
    last_was_copy = [False] * L
    offr = D["offr"].tolist()
    seg_of = [-1] * m
    g = 0
    while complete < N:
        for step in range(Q):
            for lane in range(L):
                g += 1
                if owner[lane] == N or done[lane]:
                    continue
                x = cur[lane]
                if not first[lane] and anch[x]:
                    done[lane] = True
                    continue
                first[lane] = False
                # twin tests at this chased-or-copy-start visit
                cands = []
                anyst = False
                anytw = False
                for d in (1, -1):
                    nb = x + d
                    if nb < 0 or nb >= m:
                        continue
                    pair = Pl[x] if d == 1 else Pl[x - 1]
                    if pair:
                        anytw = True
                        c["probes_pair"] += 1
                    if stepped[nb]:
                        anyst = True
                        c["probes_stepped"] += 1
                    if pair and stepped[nb]:
                        cands.append(d)
                c["visits_any_stepped_nb"] += anyst
                c["visits_any_twin_nb"] += anytw
                best = None
                for d in cands:
                    c["twin_hits"] += 1
                    y, s, j, byt, lng, lit, lngb = x, x + d, 0, 0, 0, 0, 0
                    stop = None
                    while True:
                        pair = Pl[y] if d == 1 else Pl[y - 1]
                        if not pair:
                            stop = "twin"
                            break
                        if not stepped[s]:
                            stop = "unstepped"
                            break
                        j += 1
                        w = wll[y]
                        byt += w
                        if w > 16:
                            lng += 1
                            lngb += w
                        elif w == 1:
                            lit += 1
                        y2, s2 = tgtl[y], tgtl[s]
                        assert s2 == y2 + d
                        y, s = y2, s2
                        if anch[y]:
                            stop = "seg"
                            break
                    cand = (j, d, y, byt, lng, lit, lngb, stop)
                    if best is None or (prefer == "longer" and j > best[0]):
                        best = cand
                    if prefer == "first":
                        break
                if len(cands) == 2:
                    c["both_candidates"] += 1
                if best is not None and best[0] > 0:
                    j, d, y, byt, lng, lit, lngb, stop = best
                    c["copies"] += 1
                    c["b2b"] = c.get("b2b", 0) + last_was_copy[lane]
                    last_was_copy[lane] = True
                    dist.append(offr[x] - offr[x + d])
                    c["copied"] += j
                    c["copied_bytes"] += byt
                    c["copied_long"] += lng
                    c["copied_lit"] += lit
                    c["copied_long_bytes"] += lngb
                    c["scan_steps"] += j + 1
                    jlist.append(j)
                    if ipos[x + d] < ipos[x]:
                        c["src_earlier_out"] += 1
                        if j >= 2:
                            c["e2_copies"] = c.get("e2_copies", 0) + 1
                            c["e2_visits"] = c.get("e2_visits", 0) + j
                            c["e2_long"] = c.get("e2_long", 0) + lng
                            c["e2_bytes"] = c.get("e2_bytes", 0) + byt
                    if j >= 2:
                        c["k2_copies"] = c.get("k2_copies", 0) + 1
                        c["k2_visits"] = c.get("k2_visits", 0) + j
                        c["k2_long"] = c.get("k2_long", 0) + lng
                        c["k2_bytes"] = c.get("k2_bytes", 0) + byt
                    if seg_of[x + d] == owner[lane]:
                        c["src_same_seg"] += 1
                    c["copy_" + ("seg_end" if stop == "seg" else "stop_" + stop)] += 1
                    if variant == "B":
                        yy = x
                        for _ in range(j):
                            stepped[yy] = True
                            seg_of[yy] = owner[lane]
                            yy = tgtl[yy]
                    if stop == "seg":
                        done[lane] = True
                    else:
                        c["resume_reads"] += 1
                    cur[lane] = y
                    continue
                last_was_copy[lane] = False
                stepped[x] = True
                chased_at[x] = g
                seg_of[x] = owner[lane]
                c["chased"] += 1
                w = wll[x]
                c["chased_bytes"] += w
                c["chased_long"] += w > 16
                c["chased_lit"] += w == 1
                cur[lane] = tgtl[x]
        for lane in range(L):
            if owner[lane] != N and done[lane]:
                complete += 1
                if nxt < N:
                    owner[lane] = nxt
                    cur[lane] = at[nxt]
                    first[lane] = True
                    done[lane] = False
                    nxt += 1
                else:
                    owner[lane] = N
    c["m"] = m
    c["n"] = D["n"]
    c["raw_twin_pairs"] = raw_twins
    c["twin_pairs"] = int(P.sum())
    c["long_total"] = int((wl > 16).sum())
    c["lit_total"] = int((wl == 1).sum())
    c["ndict"] = D["ndict"]
    assert c["chased"] + c["copied"] == m, (c["chased"], c["copied"], m)
    js = np.array(jlist) if jlist else np.zeros(1)
    c["j_mean"] = float(js.mean())
    c["j_p50"] = float(np.median(js))
    c["j_ge8"] = int((js >= 8).sum())
    c["j_ge32"] = int((js >= 32).sum())
    c["j_1"] = int((js == 1).sum())
    ds = np.array(dist) if dist else np.zeros(1)
    c["dist_pos"] = int((ds > 0).sum())
    c["dist_pos_le256k"] = int(((ds > 0) & (ds <= 256 * 1024)).sum())
    c["dist_pos_le32k"] = int(((ds > 0) & (ds <= 32 * 1024)).sum())
    c["dist_abs_med"] = float(np.median(np.abs(ds)))
    return c


if __name__ == "__main__":
    which = sys.argv[1] if len(sys.argv) > 1 else "x1"
    variant = sys.argv[2] if len(sys.argv) > 2 else "A"
    prefer = sys.argv[3] if len(sys.argv) > 3 else "longer"
    out = {}
    for b in blocks():
        if which != "all" and b[0] != which:
            continue
        D = build(load(b))
        c = simulate(D, variant, prefer)
        out[f"{b[0]}-b{b[1]}"] = c
        print(f"{b[0]}-b{b[1]}", json.dumps(c), flush=True)
    json.dump(out, open(f"/tmp/claude-0/s/467982003294/scratchpad/c1/census-{which}-{variant}-{prefer}.json", "w"), indent=1)
```

## Appendix B: lru.py
```python
"""C1: cache-level price of the hops the twin copy skips, by LRU stack distance (build-free).

Access streams in the shipped twelve-lane lockstep order and in the body's order (variant A census
rule), over 64 B lines: links (16 ranks a line), page tape (32 codes a line, per segment), and for
the body the rank log (16 entries a line, per segment), neighbour probes on other lines, the copy
scan's reads of the source's log, and the resume hop.  Levels by stack distance with effective
capacities L1 = 448 lines (28 KiB), L2 = 3584 lines (224 KiB); the rest L3 (a block's links fit).
"""
import sys
import json
import numpy as np

sys.path.insert(0, "/tmp/claude-0/s/467982003294/scratchpad/c1")
sys.path.insert(0, "/home/user/mibz2/research/explorations/paid-inversion-climb/captures")
from census import build, N, L, Q  # noqa: E402
from load import load  # noqa: E402

TAPE, LOG = 1 << 40, 2 << 40
KINDS = ("chase", "probe", "tape", "log_w", "log_r", "resume", "skipped")


def streams(D, body, skip=None):
    m, code, tgt, wl = D["m"], D["code"], D["tgt"], D["wl"]
    root = D["root"]
    at = [(root + i * m // N) % m for i in range(N)]
    anch = np.zeros(m, dtype=bool)
    anch[at] = True
    P = np.zeros(m, dtype=bool)
    P[:-1] = (code[:-1] == code[1:]) & (tgt[1:] == tgt[:-1] + 1)
    for a in at:
        P[a] = False
        if a > 0:
            P[a - 1] = False
    Pl, tgtl, anchl = P.tolist(), tgt.tolist(), anch.tolist()
    stepped = [False] * m
    slot_of = [None] * m          # (segment, slot) of a chased visit (rank log position)
    seg_slots = [0] * N           # tape/log fill per segment
    ev, kind, saved = [], [], []  # saved: for shipped stream, mark loads the body skips
    skipped = set()
    owner = list(range(L))
    cur = [at[k] for k in range(L)]
    resumed = [False] * L
    skipset = set()
    first = [True] * L
    done = [False] * L
    nxt, complete = L, 0
    while complete < N:
        for step in range(Q):
            for lane in range(L):
                if owner[lane] == N or done[lane]:
                    continue
                x = cur[lane]
                # the load that brought rank x's state (target load, or the resume hop)
                ev.append(x >> 4)
                if body:
                    kind.append(5 if resumed[lane] else 0)
                else:
                    kind.append(6 if (skip is not None and x in skip) else 0)
                resumed[lane] = False
                if not first[lane] and anchl[x]:
                    done[lane] = True
                    continue
                first[lane] = False
                seg = owner[lane]
                if body:
                    best = None
                    for d in (1, -1):
                        nb = x + d
                        if nb < 0 or nb >= m:
                            continue
                        if not (Pl[x] if d == 1 else Pl[x - 1]) or not stepped[nb]:
                            continue
                        y, s, j = x, nb, 0
                        path = []
                        while True:
                            if not (Pl[y] if d == 1 else Pl[y - 1]) or not stepped[s]:
                                break
                            j += 1
                            y, s = tgtl[y], tgtl[s]
                            path.append(y)
                            if anchl[y]:
                                break
                        if best is None or j > best[0]:
                            best = (j, d, y, path)
                    # neighbour probes on other lines (the state's own line is hot)
                    for nb in (x - 1, x + 1):
                        if 0 <= nb < m and (nb >> 4) != (x >> 4):
                            ev.append(nb >> 4)
                            kind.append(1)
                    if best is not None and best[0] > 0:
                        j, d, y, path = best
                        skipset.update(path[:-1])
                        sseg, sslot = slot_of[x + d]
                        for ln in range(sslot >> 4, ((sslot + j) >> 4) + 1):
                            ev.append(LOG + sseg * 1000000 + ln)
                            kind.append(4)
                        # copy token: two tape slots
                        for _ in range(2):
                            if seg_slots[seg] % 32 == 0:
                                ev.append(TAPE + seg * 1000000 + (seg_slots[seg] >> 5))
                                kind.append(2)
                            seg_slots[seg] += 1
                        if anchl[y]:
                            done[lane] = True
                        resumed[lane] = True
                        cur[lane] = y
                        continue
                stepped[x] = True
                slot = seg_slots[seg]
                slot_of[x] = (seg, slot)
                if slot % 32 == 0:
                    ev.append(TAPE + seg * 1000000 + (slot >> 5))
                    kind.append(2)
                if body and slot % 16 == 0:
                    ev.append(LOG + seg * 1000000 + (slot >> 4))
                    kind.append(3)
                seg_slots[seg] += 1
                cur[lane] = tgtl[x]
        for lane in range(L):
            if owner[lane] != N and done[lane]:
                complete += 1
                if nxt < N:
                    owner[lane], cur[lane], first[lane], done[lane] = nxt, at[nxt], True, False
                    nxt += 1
                else:
                    owner[lane] = N
    return ev, kind, skipset


def stack_distances(ev):
    """LRU stack distance (distinct lines since the previous access of the line; -1 = first)."""
    n = len(ev)
    tree = [0] * (n + 1)

    def add(i, v):
        i += 1
        while i <= n:
            tree[i] += v
            i += i & -i

    def pref(i):  # sum over [0, i)
        s = 0
        while i > 0:
            s += tree[i]
            i -= i & -i
        return s

    last = {}
    out = np.empty(n, dtype=np.int64)
    total = 0
    for t, e in enumerate(ev):
        p = last.get(e)
        if p is None:
            out[t] = -1
        else:
            out[t] = total - pref(p + 1)
            add(p, -1)
            total -= 1
        add(t, 1)
        total += 1
        last[e] = t
    return out


def levels(sd, c1=448, c2=3584):
    lv = np.full(len(sd), 3, dtype=np.int8)
    lv[(sd >= 0) & (sd < c2)] = 2
    lv[(sd >= 0) & (sd < c1)] = 1
    lv[sd < 0] = 4  # first touch of the line in this block (cold: L3 or DRAM)
    return lv


if __name__ == "__main__":
    tag, idx = sys.argv[1], int(sys.argv[2])
    D = build(load((tag, idx)))
    res = {"m": D["m"]}
    skip = None
    for body in (True, False):
        ev, kind, sk = streams(D, body, skip)
        if body:
            skip = sk
            res["skipped_ranks"] = len(sk)
        sd = stack_distances(ev)
        lv = levels(sd)
        kind = np.array(kind)
        r = {}
        for k, name in enumerate(KINDS):
            sel = kind == k
            r[name] = [int(((lv == lev) & sel).sum()) for lev in (1, 2, 3, 4)]
        res["body" if body else "shipped"] = r
    print(json.dumps({f"{tag}-b{idx}": res}), flush=True)
```

## Appendix C: lru_agg.py
```python
import json, sys
import numpy as np
price = np.array([0.67, 1.33, 4.45, 4.45])  # MLP open L1, L2, L3; cold line = L3 (wire wrote links)
rows = [json.loads(l) for l in open(sys.argv[1])]
tot = {}
M = 0; SK = 0
for r in rows:
    (k, v), = r.items()
    M += v['m']; SK += v['skipped_ranks']
    for side in ('shipped', 'body'):
        for kind, cnt in v[side].items():
            a = tot.setdefault((side, kind), np.zeros(4))
            a += np.array(cnt)
def cost(a): return float((a * price).sum())
sh_all = tot[('shipped','chase')] + tot[('shipped','skipped')]
print('m', M, 'skipped ranks', SK, round(SK/M,4))
for (side, kind), a in sorted(tot.items()):
    if a.sum() == 0: continue
    print(f'{side:8s} {kind:8s} n={int(a.sum()):8d} mix=' + ' '.join(f'{x/a.sum():.3f}' for x in a) + f'  model ns/acc={cost(a)/a.sum():.3f}  model total us={cost(a)/1e3:.1f}')
avg_sh = cost(sh_all)/sh_all.sum()
print('shipped model avg ns/visit', round(avg_sh,3))
scale_c = 1.10/avg_sh; scale_s = 1.605/avg_sh
print('scale to corrected 1.10:', round(scale_c,3), ' to stage 1.605:', round(scale_s,3))
sk = tot[('shipped','skipped')]; nsk = tot[('shipped','chase')]
print('skipped hop model ns', round(cost(sk)/sk.sum(),3), ' ratio to avg', round(cost(sk)/sk.sum()/avg_sh,3))
print('non-skipped shipped model ns', round(cost(nsk)/nsk.sum(),3))
body_hops = tot[('body','chase')] + tot[('body','resume')]
print('body hops', int(body_hops.sum()), 'model ns', round(cost(body_hops)/body_hops.sum(),3), ' vs same set in shipped order', round(cost(nsk)/nsk.sum(),3))
extra = cost(tot[('body','probe')]) + cost(tot[('body','log_r')])
print('body extra probe+logread model us', round(extra/1e3,1), ' per visit', round(extra/M,3))
d_hops = cost(body_hops) - cost(nsk)
print('body hop cost increase on retained hops (model us)', round(d_hops/1e3,1), ' per visit', round(d_hops/M,3))
saved = cost(sk)
print('saved hops model us', round(saved/1e3,1))
# per x1 scaling: per visit numbers * m_x1
mx1 = 26567581
for name, val in (('saved', saved), ('retained hop increase', d_hops), ('probes+log reads', extra)):
    print(f'  x1 ms ({name}): corrected', round(val/M*scale_c*mx1/1e6,2), ' stage', round(val/M*scale_s*mx1/1e6,2))
```

## Appendix D: price.py
```python
"""C1 itemised price of the twin-copy body (x1 CPU ms, 10t_direct). Counts: given census facts
(x1, 233 blocks) + structural ratios from the independent capture census (census.py, lru.py)."""
GHZ = 4.88                      # i9 at ten threads (atlas rand_hop_l1_32k note: 5.294/4.881 GHz)
m, n = 26_567_581, 209_697_662
Vc = round(0.744 * m)           # chased visits (spellings remain 74.4%)
Vk = m - Vc                     # copied visits
K = 417_288                     # copies (j >= 2)
Rs = Vk - K                     # link reads saved: j - 1 a copy (24.0% of m)

Bk = 44_441_545                 # bytes copied
# structural ratios from the capture census (variant A = copied ranks are not sources, j >= 2)
early_c, early_v, early_b = 0.7347, 0.7404, 0.7223     # source earlier in output: copies, visits, bytes
long_k, long_e = 0.0482, 0.0446                          # long-word share: all copied, earlier-source copied
dec_per_K, scans_per_K = 1.668, 1.803                    # decisions (j>=1 hits) and scans per j>=2 copy
xline = 0.129                                            # chased visits with a neighbour on another line
twin_pair = 0.379                                        # x1 twin-pair fraction (16.5M of 26.6M break)
bias = 0.753                                             # skipped hop / average hop (LRU model)
scale = 0.399                                            # LRU model ns -> real (1.10 ns/hop average)
logr_per_copied = 45379 / 215535                         # scan log-line reads per copied visit (LRU)
P = dict(hop_corr=1.10, hop_stage=42.644e6 / m, miss=3.65, le16=0.52, long=14.11, chunk=0.017,
         l1l2=0.006, costmap_visit=72.84e6 / m)
uop_est = 1 / (3.2 * GHZ)       # ns a µop at IPC 3.2
uop_lb = 1 / (4.0 * GHZ)        # ns a µop at the issue-width bound
ms = lambda cnt, ns: cnt * ns / 1e6
items = []
def it(name, cls, kind, cnt, ns_est, ns_lb):
    items.append((name, cls, kind, cnt, ns_est, ns_lb, ms(cnt, ns_est), ms(cnt, ns_lb)))

Ve = round(early_v * Vk); Ke = round(early_c * K); Be = round(early_b * Bk)
# savings (negative); lb column = the most generous saving
it("S1 chase hops skipped", "PRICED", "save", Rs, -P["hop_corr"] * bias, -P["hop_stage"])
it("S2 tape code writes skipped (2 B)", "PRICED", "save", Vk, -2 * 0.02, -2 * 0.05)
it("S3 spelling skipped (est: earlier-source byte copies, atlas per-word; lb: all copied, cost-map visit price less copy bytes)",
   "PRICED/UNKNOWN", "save", Vk,
   -(Ve * (long_e * P["long"] + (1 - long_e) * P["le16"])) / Vk, -(P["costmap_visit"] - 6.53 * P["chunk"]))
# copy execution (the work itself)
it("X1 memcpy of copied bytes (est: earlier-source copies + L3 source lines; lb: all bytes at chunk32)", "PRICED", "work", Bk,
   (Ke * (12 * uop_est + 0.5 * P["miss"] + 0.15 * 2 * 4.45 * scale) + Be * P["chunk"]) / Bk, P["chunk"])
# bookkeeping
cyc = 9.2 / (P["hop_corr"] * GHZ)  # shipped chase IPC check: 9.2 Ir in 5.37 cycles
base_cyc = P["hop_corr"] * GHZ
it("B1 per chased visit: rank keep, 2 neighbour loads, mark tests, twin bits, candidate, mark store, log entry, cursor, bound",
   "UNKNOWN(est)/PRICED(lb)", "book", Vc, (max(base_cyc, (9.2 + 16) / 3.2) - base_cyc) / GHZ,
   (max(base_cyc, (9.2 + 15) / 4.0) - base_cyc) / GHZ)   # lb +13 µops, +2 for E4 segment byte lengths
it("B2 neighbour probes on another line (twin pairs only, P-first)", "PRICED", "book", round(twin_pair * xline * Vc),
   3.102 * scale, 0.67 * scale)
it("B3 rank log writes (4 B a chased visit)", "PRICED", "book", Vc, 4.45 * scale / 16, 4 * P["l1l2"])
it("B4 dirty links lines written back (in-place marks)", "UNKNOWN", "book", round(0.557 * 26_567_581), 0.1, 0.0)
it("B5 twin-pair bitset P built from links (sequential pass)", "PRICED", "book", m, 2.0e6 / m, 4 * P["l1l2"])
it("B6 retained hops dearer (log, probe, P footprint pollution)", "PRICED(model)", "book", m, 1.02e6 / m, 0.0)
it("B7 copy-decision mispredicts (est: every j>=1 hit; lb: every copy)", "PRICED", "book", K,
   dec_per_K * P["miss"], P["miss"])
it("B8 copy scans: setup, SIMD scan, exit mispredicts, source log-line reads", "PRICED", "book", K,
   (scans_per_K * 15 * uop_est + (Vk / K) * 0.7 * uop_est + 0.2 * scans_per_K * P["miss"]
    + (Vk / K) * logr_per_copied * 2.829 * scale),
   (10 * uop_lb + (Vk / K) * 0.5 * uop_lb + 0.67 * scale + (Vk / K) * 2 * uop_lb))  # lb incl. E4 byte length
it("B9 lane quanta of variable fill (len != 32 path)", "UNKNOWN", "book", round(0.71 * Vc / 32), 0.6 * P["miss"], 0.0)
it("B10 fallback: reject mark codes in batches", "PRICED", "book", Vc, 0.1 * uop_est, 0.05 * uop_lb)
it("B11 emit: byte offset at each 32-slot quantum", "PRICED", "book", round(m / 32), 0.4e6 / (m / 32), 0.04e6 / (m / 32))
it("B12 emit: copy-token recognition mispredict", "PRICED", "book", K, P["miss"], 0.5 * P["miss"])
it("B13 emit: source byte offset (segment check, quantum offset, re-sum ~16 widths, end offset)", "PRICED", "book", K,
   early_c * 100 * uop_est, 31 * uop_lb)
it("B14 emit: later-source tokens spelled from the source tape (dispatch, exit)", "PRICED", "book", K,
   (1 - early_c) * (40 * uop_est + P["miss"]), 0.0)

base = 42.644 + 127.829
tot_est = sum(x[6] for x in items); tot_lb = sum(x[7] for x in items)
book_est = sum(x[6] for x in items if x[2] == "book"); book_lb = sum(x[7] for x in items if x[2] == "book")
for x in items:
    print(f"{x[0][:96]:96s} {x[1]:22s} cnt={x[3]:>11,} est={x[4]:8.3f} ns {x[6]:8.2f} ms | lb={x[5]:8.3f} ns {x[7]:8.2f} ms")
print(f"bookkeeping est {book_est:.2f}  lb {book_lb:.2f}")
print(f"delta est {tot_est:+.2f}  lb {tot_lb:+.2f}")
print(f"body total est {base + tot_est:.2f}  lb {base + tot_lb:.2f}  (budget 159.89; stage base {base:.3f})")
print(f"corrected basis: shipped {29.2 + 127.829:.2f}, budget_eff {29.2 + 127.829 - 10.58:.2f}, body est {29.2 + 127.829 + tot_est:.2f}")
sav_est = -sum(x[6] for x in items if x[2] == "save"); sav_lb = -sum(x[7] for x in items if x[2] == "save")
print(f"gross saving est {sav_est:.2f} lb(generous) {sav_lb:.2f}; allowed added cost est {sav_est - 10.58:.2f} lb {sav_lb - 10.58:.2f}")
# conditional lower bounds
s3_atlas_all = (Vk * (long_k * P["long"] + (1 - long_k) * P["le16"])) / 1e6
s3_pmu = 0.256 * 14.8
lbs = base + tot_lb
c1 = lbs + (-[x for x in items if x[0].startswith("S3")][0][7]) - s3_atlas_all
c2 = c1 + ms(Rs, P["hop_stage"]) - ms(Rs, P["hop_corr"])
c3 = c2 + s3_atlas_all - s3_pmu
print(f"lb with atlas per-word spelling on all copied visits ({s3_atlas_all:.2f} ms): {c1:.2f}")
print(f"  ... and the corrected hop price (1.10 ns): {c2:.2f}")
print(f"  ... and the PMU visit-work reading (<= {s3_pmu:.2f} ms): {c3:.2f}")
print("per-unit: shipped chase 9.2 Ir/visit, IPC", round(9.2 / (P['hop_corr'] * GHZ), 2))
```
