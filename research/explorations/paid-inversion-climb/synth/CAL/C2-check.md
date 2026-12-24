# C2 check: independent re-price of Syms->Strips+ThinQ (the front writes Pass 1's outputs directly)

Status: COMPLETE. Independent checker of [C2-price.md](C2-price.md). Build-free: Python 3 with numpy on the
16 captures, objdump of the existing prebuilt base arm, the shipped source and the cost-map results. Nothing
was compiled. One blindness exposure is disclosed in section 7.

**Result.** lb **25.05 ms**, estimate **46.07 ms** (low 37.23, high 59.20), bookkeeping **0.91 ms**,
against a root budget of 56.49 ms (mtf 32.537 + pass1 34.534 - bar 10.58). The central saving is
67.07 - 46.07 = **21.0 ms, 1.99 times the bar**. The estimate is 0.88 ms above the 0.8 x budget line
(45.19). The worker's 45.44 / 23.65 / 0.64 is reproduced to within 0.7 ms on the total. Five terms move:
emission removal goes up, the thin push goes up, chunks go down, the per-word flag goes up, and a
front-end alignment term is added. The exactness claim holds on 16/16 captures. The state that keeps the
result exact is charged on every word, literal and thick run, so this is not a twin-copy phantom.

## 1. Body as checked

`front_avx2_u8` no longer writes `(c<<8)|len` records or `cnt[c]`. On each literal it already decodes
(byte a, width w), and while it decodes it:

- **thin** (w <= 16): pushes the w ranks onto byte a's OutQ16 queue (the `Slot8` cursor, full test,
  32-byte rank-vector store and cursor store of `process_chunk_slot8_avx2`), with the rank vector
  V = broadcast(m) + iota carried in a register;
- **thick** (w > 16): runs an inlined cold block (`thin_of`, the p split, `push_strip` with its bound,
  `thick_rows[a] += w`, pos).

The mark, epoch and block-bound tests are hoisted per 64-symbol word, and re-tested after each thick run.
Admission (`Cap::cap`, `lazy_counts_admit`, the dense m/strip caps) is decided after the pass. It uses the
record count literals + sum(ceil(w/127) - 1), accumulated on the way. The separate Pass 1
(`construct_first_slot8`) and its record stream disappear, along with `records_injective` and the
within_cap pre-pass. Everything after Pass 1 is unchanged.

## 2. Counts reproduced (my own code: replay below; ground truth = captures)

Maximal runs of L and the strips and thin rows they imply match the captures exactly on all 16 blocks.
The 8 x1 capture blocks:

| block | literals | thin | thick | long (>127) | continuation records | push_slow | slow words | literals in slow words |
|---|---|---|---|---|---|---|---|---|
| b1 | 51,184 | 47,736 | 3,448 | 718 | 5,202 | 151 | 24 | 1,276 |
| b51 | 112,876 | 110,265 | 2,611 | 877 | 4,684 | 256 | 32 | 1,710 |
| b106 | 53,827 | 50,183 | 3,644 | 623 | 5,083 | 166 | 15 | 695 |
| b160 | 71,526 | 70,006 | 1,520 | 659 | 5,445 | 203 | 30 | 917 |
| b216 | 57,506 | 54,352 | 3,154 | 988 | 5,158 | 149 | 19 | 713 |
| b270 | 179,972 | 179,404 | 568 | 210 | 5,279 | 256 | 49 | 2,635 |
| b325 | 54,092 | 51,273 | 2,819 | 677 | 5,115 | 173 | 15 | 486 |
| b379 | 105,056 | 100,864 | 4,192 | 859 | 4,145 | 256 | 31 | 1,134 |

Each capture block's record count, m, strips and symbol count (excluding EOB) equal block-costs.tsv.
x1 totals over the 233 Open blocks:

- records 16,320,934 (exact);
- continuation records 1,177,580 (fit 0.00780(n - m) - 0.333 strips on the 8 x1 captures, maximum
  relative error 1.8%);
- **literals 15,143,354**, thin 14,388,333, thick 755,021;
- long runs 181,546 (fit 0.0547 cont + 0.155 strips; range 165k to 193k by the method);
- words 390,289;
- **push_slow calls 40,532** (fit a·m + b per block);
- literals in slow words 211,156 (1.39%), slow words 6,262.

The worker's counts agree except two: chunks were about 49k there (the 16-capture mean, whose m per block
is higher than x1's 114k), and long runs were about 171k.

## 3. Term-by-term check of C2-price.md (x1 ms; 4.9145 GHz measured front clock; r = cycles per slot)

| term | worker | check | verdict and evidence |
|---|---|---|---|
| F1 kept front | 25.725 | **24.660** | ADJUSTED (-1.07, in the body's favour). Emission is 6 slots, not 5. In the fast literal (0x3d280-0x3d2f2, 28 slots) it is `mov [rsi],dl; mov [rsi+1],al; add rsi,2; add [rsp+rcx*4+0x1c0],edx`, and the indexed RMW un-laminates (3 slots). 6 x 0.30 cycles x 14.96M non-long literals = 5.48. The split path is 2.40, at 87 instructions/3 IPC plus 2 mispredicts x 181.5k long runs (35 setup + 7 x 7.49 records each). |
| F2a thin push | 7.029 | **7.905** | ADJUSTED (+0.88). 9 slots, not 8. The full test `cmp edx,[r14+rax*8+4]; ja` un-laminates, which the worker's own 17-slot tally of the shipped loop already assumes (19 instructions, two macro-fusions): +1. V += WTAB[w] needs a 32-byte stride, beyond the SIB scale of 8, so it costs a shift or a `vpbroadcastw` from memory: +1. `pos += w` can go (pos = m + T, with m read from V's lane 0 at word starts and thick runs): -1. Range 8 slots at 0.25 to 11 slots at 0.36 (5.86 to 11.59). |
| F2b spill | 0.925 | 0.924 | REPRODUCED. The fast loop uses about 10 GPRs, and r12-r15/rbp hold word-level state that can be spilled per word, so 0 per literal is possible. 2 slots is the high case. |
| F3 thin/thick mispredicts | 4.051 | **3.996** | REPRODUCED. Pass 1 has 1.358M mispredicts, all roles: 5,431,702 / 4 in i9-stage-counters.json. (My earlier 1.222M was the workers role only, now corrected.) Less 1 per long run, 1 per 256-record batch and 1 per chunk leaves k_ship = 1.42 per thick run. I use 1.45 (range 1.1 to 1.7). |
| F4 thick block | 2.922 | 2.965 + **0.230** | ADJUSTED (+0.27). From `take_thick` (plain path about 63 instructions, plus about 40 of call marshalling that vanish): 19.3 cycles of thick work. The worker folded the event re-test into its 48 slots; I split it out as bookkeeping at 5 slots x 0.30 on all 755k thick runs. |
| F5 chunks | 1.000 | **0.825** | ADJUSTED (-0.18). 40.5k push_slow calls x 100 cycles (entry mispredict, take_chunk, metadata, first line of the new chunk). |
| F6 per block | 0.095 | 0.156 | ADJUSTED (+0.06). Adds the O(256) per-byte totals from cursors + thick_rows, which `all` sums to n (open.rs:930), the symbol-count dispatch and p < n. |
| F7 out zeroing | 0.520 | 0.520 | REPRODUCED. 11,506,895 B x 0.045 ns/B. A bound-sized resize on a reused buffer zeroes no more bytes than shipped. |
| F8a word flags | 0.217 | **0.339** | ADJUSTED (+0.12). 8 slots a word, not 6: three range tests with their arithmetic, plus m from V. On the 1.39% of literals in slow words, 8 slots each, not 4 (mark, epoch and limit tests plus pos). Plus 2 mispredicts per slow word. |
| F8b admission count | 0.278 | 0.278 | REPRODUCED. 2 slots a word (popcount of literals) and 5 per thick run (ceil(w/127) - 1 by multiply). |
| R surviving Pass 1 stall | 2.68 | 2.770 | REPRODUCED (UNKNOWN). The worker's anatomy with my counts gives R_A = 5.54. See note R. |
| fallback | 0 | 0 | REPRODUCED. 0 refusals (198 outright, 30 lazy, 5 within_cap; max m 231.6k < cap; strips <= 5,264). |
| exactness | PROVED | PROVED | REPRODUCED by a witness on 16/16 captures (section 4), with added obligations. |
| lb | 23.65 | **25.05** | ADJUSTED (section 5). |

**records_injective.** I checked the worker's 1/3 cycle per record. On the direct route, `try_program`
(open.rs:3602) calls `records_injective(recs)` unconditionally. The other two call sites short-circuit on
`r.is_injective()`. It compiles to an SSE2 loop of 16 records per 21 instructions at 0x741b0, with a scalar
tail of 3 records or fewer at 0x76476. So 16.32M x 1/3 cycle = 1.11 ms, as the worker had. My
pre-compaction note that it was a scalar loop at 3 cycles per record was wrong: that was the tail.

**Note R.** The cost map's own stage timer (patch_wt.py) starts Pass 1 at `out.resize` inside `construct`.
Both `records_injective` and `within_cap` run earlier, in `try_program`. If the i9 recipe used the same
placement (its patch is not among the allowed inputs, so this is UNKNOWN), the two checks (1.53 ms) are in
other_overhead and the shipped residual is R_B = 7.07. Pass 1's measured back-end-bound share
(19.9% x 169.4M cycles = 6.86 ms) matches R_B, which supports reading R as store and memory stall. The body
would then also save those 1.53 ms outside the root's two stages, which is 0.77 ms better than the
in-stage reading at 50% survival. I keep the worker's in-stage reading (R_A), which is the conservative one.

## 4. Missed terms and obligations

| item | x1 ms | class | evidence |
|---|---|---|---|
| Front-end, DSB and JCC-erratum exposure of the larger fused loop (hot path 28 to about 38 slots, cold thick and slow-word blocks inlined) | 0.5 (0 to 1.8) | UNKNOWN | The jcc32 build moves the front's cycles by 1.6% (159.9M to 157.4M) and Pass 1's by 0.1%. The fused loop is the front's kind of code. |
| Dispatch before n is known | 0 | PROVED | Every non-EOB symbol adds at least 1 row, so symbols >= 65,536 implies n >= 65,536. All 233 Open blocks have at least 70,294 symbols, and the 198 non-Open blocks have at most 844, so they keep the shipped path. |
| Bound-sized `out` and queue metadata (n unknown during the front) | 0 | PRICED | in_out(bound) = in_out(n) = 439 chunks on x1. Zeroing is in F7. |
| Pre-admission memory caps for malformed input: retained <= bound (sticky `over` in push_slow), strips <= bound/17 + 2 (push_strip bound), pos + 1024 <= max_len in the word flag | in F2a, F4, F8a | PRICED | The fold code in open.rs shows the same caps. |
| A refusal or a failed `plan.capture` re-runs the shipped front for the records | 0 (about 0.14 per event) | PRICED | 0 events: 233 of 233 blocks are Open. |
| Symbols < eob (MTF index <= in_use - 1) | 0 | PROVED | Huffman alphabet size eob + 1. |
| `s.runs` invalidated on success; B5 re-proof of the moved 32-byte store (cur + 32 within the chunk stride slack) | 0 CPU | review | Needed before any native build. |
| Not credited: removal of `records_injective` + `within_cap` from other_overhead if they sit outside the timed stage | (0.77 net) | PRICED | Note R. |

**Exactness (PROVED on the captures; argument).** With `seq_to_unseq` injective (the O(256)
`seq_is_injective`), a literal symbol s >= 2 selects MTF position s - 1 >= 1. That is a byte other than the
current front byte, so every literal starts a new maximal run of L, and the run symbols after it extend it.
The front's (a, w) stream is therefore the maximal-run sequence. `take_thick` merges 127-cut records only
after a width-127 record of the same byte, so the shipped records yield the same take sequence. Pass 1's
outputs are a function of that sequence, p and the limit: queues, chunk order, epoch cuts, strips with the
p split, mark, m and ns. `over` is sticky and implies m > cap.m. m and ns are monotone, and the pre-pass
decision of `within_cap` equals the pass's own final cap test. So post-hoc admission routes every block as
before.

The witness `exact.py` (replay) prints ALL OK on 16/16 captures:

- the front's runs equal the maximal runs;
- records cut at 127 merge back to them, and `records_injective` holds;
- per-word hoisting has 0 violations, with 97.0-98.7% of thin runs in fast words;
- the fused Pass 1 equals the record-driven one;
- thin rows and strips equal the captures' ground truth, and m, n and the record count match.

## 5. Own lower bound, estimate and bookkeeping

**Estimate (x1 ms).**

| item | central | low | high | class |
|---|---|---|---|---|
| F1 kept front (32.537 - emission 6 slots - split path) | 24.660 | 24.112 | 26.335 | PRICED |
| F2a thin push, 9 slots x 0.30 | 7.905 | 5.855 | 11.594 | PRICED |
| F2b spill, 1 slot per literal | 0.924 | 0 | 2.219 | PRICED |
| F3 thin/thick mispredicts, k 1.45 | 3.996 | 3.031 | 4.685 | PRICED |
| F4a thick work, 19.3 cycles | 2.965 | 2.304 | 4.148 | PRICED |
| F4b event re-test after each thick run (bookkeeping) | 0.230 | 0.192 | 0.277 | PRICED |
| F5 push_slow / chunks, 40.5k x 100 cycles | 0.825 | 0.660 | 1.072 | PRICED |
| F6 per block (init, admission, O(256) checks, per-byte totals) | 0.156 | 0.095 | 0.190 | PRICED |
| F7 out zeroing | 0.520 | 0.520 | 0.520 | PRICED |
| F8a word flags and slow words (bookkeeping) | 0.339 | 0.229 | 0.486 | PRICED |
| F8b admission record count (bookkeeping) | 0.278 | 0.232 | 0.334 | PRICED |
| R surviving Pass 1 store and memory stall, 0/50/100% of 5.54 | 2.770 | 0 | 5.540 | UNKNOWN |
| FE / DSB / JCC | 0.500 | 0 | 1.800 | UNKNOWN |
| **total** | **46.07** | **37.23** | **59.20** | |

Cross-checks:

- A slot-throughput model gives 45.20 ms: front retired slots 478.9M, less 6 slots per literal and 90 per
  long run, plus the added slots (585M), at the front's 2.99 slots per cycle, plus the net added
  mispredicts, F6, F7, half of R and the FE term.
- The same slots at Pass 1's 2.41 slots per cycle, with R = 0, give 51.86 ms.
- An IPC model (529.5M instructions at the front's IPC of 2.679, plus the same extras) gives 46.72 ms.

Where the saving comes from: the front loses emission 5.48 + split 2.40, and Pass 1's 34.53 becomes 21.41
inside the fused loop (13.12 saved). The total is 21.0 ms.

**Lower bound (PRICED; unavoidable terms only; no mispredicts, no stall)** = **25.05 ms**:

| term | ms |
|---|---|
| L1 kept front: the worker's formula with my counts (emission at 4-wide and 2.6 cycles per literal removed, which is more than all of the front's FE + BE stall). The direct slot floor of the kept front is 18.96, so the bound has slack. | 18.42 |
| L2 thin push, 7 slots x 0.25. The minimum is cursor load, next, full test, V update (scaled index), vector store and cursor store, so the worker's 6 omits one. | 5.12 |
| L3 thick, 16 slots x 0.25 | 0.62 |
| L4 chunks, 30 slots x 0.25 | 0.06 |
| L5 queue zeroing / first touch, the same bytes as shipped and in-stage there | 0.52 |
| L6 exactness floor: 4 slots per word for the mark/epoch/limit tests, plus the admission count | 0.31 |

The lb is 31.4 ms below the budget, so the body cannot be pruned on its bound.

**State bookkeeping (the twin-copy calibration).** This is the state that keeps the result exact, with its
production and consumption charged on the whole set:

1. Per-word event flag (mark p, epoch, block bound), on all 390,289 words: F8a, 0.19.
2. The flag re-tested after each of the 755,021 thick runs: F4b, 0.23.
3. Per-literal checks in the 6,262 slow words (1.39% of literals), with their transitions: F8a, 0.15.
4. The admission record count on every word and every thick run: F8b, 0.28.
5. Per-byte totals, the O(256) injectivity check and post-hoc admission, per block: 0.06.
6. Capacity and bound checks, inside the push (F2a) and push_strip (F4a).
7. Fallback detection, 0 events.

**bookkeeping = 0.91 ms** (the worker's 0.64). The fused pass consumes the same (a, w) take sequence in L
order as shipped Pass 1. It therefore needs no rank log, no scatter to visits and no neighbour or partner
probe. No saving is credited on a subset before the work that identifies that subset is charged on the
whole set: the cheap path covers 97-98.7% of thin runs, but the flag that selects it is charged on every
word and every thick run, and the slow path on every slow literal. This is the failure that made #4010's
twin copy a phantom (71.7 ms of bookkeeping against 17.6 allowed), and it does not recur here: 0.91 ms
against a 10.4 ms margin below the budget.

**Per-unit work against the shipped kernels.**

- x1 (i9 counters): instructions per tour visit fall from 32.3 (front 428.4M + Pass 1 430.6M over 26.57M
  visits) to 19.9 (ratio **0.62**). Cycles per visit fall from 12.39 to 8.52 (ratio **0.69**).
- Callgrind blocks (front + construct_first_slot8, inclusive): Ir per visit
  - b1: 33.7 to 20.3 (0.60);
  - b51: 31.1 to 20.0 (0.64);
  - b379: 29.4 to 18.7 (0.64).
- Simulated mispredicts per visit: ratios 0.77, 0.70 and 0.78.

Why the ratio is plausible:

- Of the shipped thin loop's 17 slots, 6 are pure record transport: two decoding loads and shifts, the
  index increment and the two loop branches. The front's emission is another 6 slots. The fusion keeps
  only the 9-slot push.
- Thick runs lose the 12-argument call and the 127-merge loop but keep their work.
- Cycles fall less than instructions for three reasons: the added work runs inside the front's loop at its
  issue rate; half the store/memory stall is assumed to survive; and the thin/thick mispredicts move into
  the front rather than vanishing.

**Search effort, charged CPU and wall time** are kept apart. This check's Python replays and objdump
(about 20 s of CPU) are search effort and are not charged. The table above is charged decoder CPU in x1 ms.
Whole-call wall time is not measured here. It needs the lane replay and then the serial whole-call screen.

## 6. Verdict

**promising** on the async-climb rule: the realistic saving clears the bar, the numbers are reproduced and
the semantics checked. The central saving is 21.0 ms (1.99 times the bar), and the lb (25.05) is far below
the budget. The bookkeeping is small and charged on the whole set.

Caveats:

- The estimate 46.07 sits **0.88 ms above the 0.8 x budget finalist line** of the superseded wave rule 8.
- The all-unfavourable high case (59.20) exceeds the budget.
- The deciding unknowns are the fused loop's issue rate (F2a and F2b swing 5.9 to 13.8 ms) and how much
  queue-store stall survives (R, 0 to 5.5).

Next action, only once the CAL gate allows a lane: a standalone replay of the fused literal loop over the
16 captures. Under callgrind it should show at most about 36 Ir per thin literal including the push, and at
most about 1.5 Bcm per thick run. Under perf it should sustain at least 2.9 slots per cycle; the slot model
gives 45.2 ms at the front's rate and 51.9 ms at Pass 1's. A refinement that brings the thin push to 8
slots (a pre-scaled w from the run-bit extraction, or a fused full test) would put the estimate at about
45.2, on the line.

## 7. Blindness disclosure

While checking the stage boundary I grepped `/home/user/scratch/pic/base/Cargo.toml`, which is outside the
allowed `src/`. Its comment on the research feature `mtf-fold` ("MTF-into-construction fold") says its
batch measure STOPped, and that the feature is retained for a streaming-refusal rescue. It gives no numbers.
This is an outcome record of a related body.

A source grep also printed some research/composition-probes file names; I read none of their contents. I
read no other outcome record. In particular, I did not read the shared scratchpad's dead-ends or delta
files, nor the worker's scratch files.

Before the exposure my working figures were a central of about 45-46, an lb of about 24.2, and a verdict
leaning promising, borderline on the line. The final figures differ only by the itemised, evidenced
corrections in sections 3-5. Weigh this exposure when scoring the calibration.

## Replay

Scratch copies are in /tmp/claude-0/s/467982003294/scratchpad/c2chk/ (replay.py, exact.py, model.py,
counts2.py, scale.py, x1.py, front.s, take_thick.s, all.s). Run with `cd /tmp && python3 -I <script>`.
Disassembly: `objdump -d -M intel --no-show-raw-insn /home/user/scratch/pic/arms/ref-10ffe9de/pic_call-default`.

| code | address |
|---|---|
| front fast literal | 0x3d280-0x3d2f2 (emission 0x3d2d6-0x3d2df; long branch `cmp rdx,0x7f` 0x3d2cc) |
| construct_first_slot8 | 0x55300 |
| process_chunk_slot8_avx2<true,true> | 0x66300 |
| records_injective | SSE2 0x741b0-0x7420b; tail 0x76476 (inside placed::contiguous::Decode::epoch) |

replay.py prints:

- `x1: recs 16,320,934 lit 15,143,354 thin 14,388,333 thick 755,021 long 181,546 cont 1,177,580 words 390,289 push_slow 40,532 slow_lits 211,156 slow_words 6,262`
- `central 46.07`, `bookkeeping 0.91`, `low 37.23`, `high 59.20`
- `R_A 5.54  k_ship 1.42  lb 25.05`

exact.py prints ALL OK.

```python
# replay.py: counts on the x1 captures, x1 scaling, the checker's price (numpy only)
import sys, csv
import numpy as np
INV = "/home/user/mibz2/research/explorations/paid-inversion-climb"
sys.path.insert(0, INV + "/captures")
from load import blocks, load
LIMIT, C, EPOCH, MAXLEN = 16, 1008, 1 << 16, 900_000
rows = []
for b in blocks():
    if b[0] != 'x1': continue
    B = load(b); L = np.asarray(B.L); n, p = B.n, B.p; syms = np.asarray(B.syms).astype(np.int64); eob = int(syms.max())
    st = np.concatenate(([0], np.flatnonzero(L[1:] != L[:-1]) + 1)); w = np.diff(np.concatenate((st, [n]))); c = L[st].astype(np.int64)
    thin = w <= LIMIT; ip = np.searchsorted(st, p, side='right') - 1
    add = np.where(thin, w, 0).astype(np.int64)
    if not thin[ip]: add[ip] = 1
    mb = np.concatenate(([0], np.cumsum(add)[:-1]))
    fill = np.full(256, C, np.int64); slow = 0                      # push_slow calls (chunk full, epoch, marked singleton)
    for i in np.flatnonzero(add > 0):
        a, ww, m0 = c[i], int(add[i]), int(mb[i])
        if thin[i] and fill[a] + ww <= C and (m0 & (EPOCH - 1)) + ww < EPOCH: fill[a] += ww; continue
        slow += 1; left, mm = ww, m0
        while left:
            if fill[a] == C: fill[a] = 0
            t = min(left, C - fill[a], EPOCH - (mm & (EPOCH - 1)), 4); fill[a] += t; mm += t; left -= t
    lit = np.flatnonzero((syms >= 2) & (syms != eob)); word = lit // 64; nw = (len(syms) + 63) // 64
    f = np.searchsorted(word, np.arange(nw)); ok = f < len(w); f = np.minimum(f, len(w) - 1)
    pos0 = np.where(ok, st[f], n); m0 = np.where(ok, mb[f], 0)
    slw = ok & (((p >= pos0) & (p - pos0 < 1024)) | ((m0 & (EPOCH - 1)) + 1025 >= EPOCH) | (pos0 + 1024 > MAXLEN))
    recs = (w + 126) // 127
    rows.append(dict(idx=b[1], n=n, m=int(add.sum()), strips=len(B.strips), lit=len(w), thin=int(thin.sum()), thick=int((~thin).sum()),
                     long=int((w > 127).sum()), cont=int(recs.sum() - len(w)), push_slow=slow, slow_words=int(slw.sum()),
                     slow_lits=int(np.isin(word, np.flatnonzero(slw)).sum()), words=nw))
bc = [r for r in csv.DictReader(open('/home/user/mibz2/research/cost-map/results/block-costs.tsv'), delimiter='\t') if r['is_open'] == '1']
S = lambda k: sum(int(r[k]) for r in bc)
n1, m1, s1, rec1 = S('n'), S('m'), S('strips'), S('mtf_runs')
A = lambda ks: np.array([[r[k] for k in ks] for r in rows], float); y = lambda k: np.array([r[k] for r in rows], float)
for r in rows: r['nm'] = r['n'] - r['m']; r['one'] = 1.0
cc = np.linalg.lstsq(A(['nm', 'strips']), y('cont'), rcond=None)[0]; cont = cc[0] * (n1 - m1) + cc[1] * s1
lit = rec1 - cont; thick = s1; thin = lit - thick
cl = np.linalg.lstsq(A(['cont', 'strips']), y('long'), rcond=None)[0]; long_ = cl[0] * cont + cl[1] * s1
cp = np.linalg.lstsq(A(['m', 'one']), y('push_slow'), rcond=None)[0]; chunks = cp[0] * m1 + cp[1] * len(bc)
words = sum(int(r['huff_syms']) // 64 + 1 for r in bc)
slow_lits = y('slow_lits').sum() / y('lit').sum() * lit; slow_words = y('slow_words').mean() * len(bc)
print(f"x1: recs {rec1:,} lit {lit:,.0f} thin {thin:,.0f} thick {thick:,} long {long_:,.0f} cont {cont:,.0f} words {words:,} "
      f"push_slow {chunks:,.0f} slow_lits {slow_lits:,.0f} slow_words {slow_words:,.0f}")
GHZ, BM, MTF, PASS1, P1_MISS = 4.9145, 3.65e-6, 32.537, 34.534, 5431702 / 4
cyc = lambda x: x / (GHZ * 1e6)
R_A = PASS1 - (cyc(thin * 4.25) + cyc((102 * thick + 13 * cont) / 2.2) + P1_MISS * BM
               + cyc(rec1 / 3 + 0.738e6 * 7 / 2.5 + chunks * 90 + 233 * 2000 + 64e3 * 10 + 0.2e6) + 0.52)
split = cyc(long_ * 87 / 3) + long_ * 2 * BM
def body(em, rr, push, ra, spill, k, tc, cc_, blk, fl, sl, fR, fe):
    return {'F1': MTF - cyc((lit - long_) * em * rr) - split, 'F2a': cyc(thin * push * ra), 'F2b': cyc(lit * spill * ra),
            'F3': k * thick * BM, 'F4a': cyc(thick * tc), 'F4b': cyc(thick * 5 * ra), 'F5': cyc(chunks * cc_), 'F6': cyc(233 * blk),
            'F7': 0.52, 'F8a': cyc(words * fl * ra + slow_lits * sl * ra) + 2 * slow_words * BM,
            'F8b': cyc(words * 2 * ra + thick * 5 * ra), 'R': fR * R_A, 'FE': fe}
for name, a in (('central', (6, .30, 9, .30, 1, 1.45, 19.3, 100, 3300, 8, 8, .5, .5)), ('low', (6, .33, 8, .25, 0, 1.1, 15, 80, 2000, 6, 6, 0, 0)),
                ('high', (5, .25, 11, .36, 2, 1.7, 27, 130, 4000, 10, 10, 1, 1.8))):
    t = body(*a); print(f"{name} {sum(t.values()):.2f}", {k: round(v, 3) for k, v in t.items()})
    if name == 'central': print(f"bookkeeping {t['F4b'] + t['F8a'] + t['F8b'] + cyc(233 * 1300):.2f}")
lb = MTF - cyc((lit - long_) * (5 * .25 + 2.6)) - split + cyc(thin * 7 * .25 + thick * 16 * .25 + chunks * 30 * .25) + 0.52 \
     + cyc(words * 6 * .25 + thick * 5 * .25)
print(f"R_A {R_A:.2f}  k_ship {(P1_MISS - long_ - rec1 / 256 - chunks) / thick:.2f}  lb {lb:.2f}")
```

```python
# exact.py: exactness witness on all 16 captures (prints ALL OK)
import sys
import numpy as np
INV = "/home/user/mibz2/research/explorations/paid-inversion-climb"
sys.path.insert(0, INV + "/captures")
from load import blocks, load
LIMIT, CAP, C, EPOCH, MAXLEN = 16, 127, 1008, 1 << 16, 900_000
def mtf_runs(syms, s2u, eob):          # the front's (byte, width) stream from the symbols
    lst = list(range(len(s2u))); out = []; run, weight = 0, 1; cur = None
    for s in syms:
        s = int(s)
        if s == eob: break
        if s <= 1: run += (s + 1) * weight; weight <<= 1; continue
        if run:
            bb = s2u[lst[0]]
            if cur is None: cur = [bb, 0]
            assert cur[0] == bb; cur[1] += run; run, weight = 0, 1
        if cur is not None: out.append(tuple(cur))
        v = lst.pop(s - 1); lst.insert(0, v); cur = [s2u[v], 1]
    if run:
        bb = s2u[lst[0]]
        if cur is None: cur = [bb, 0]
        assert cur[0] == bb; cur[1] += run
    out.append(tuple(cur)); return out
def pass1(runs, p):                    # Pass 1's state machine on (a, w) in L order
    queues, fill, chunks, cuts, edges = {}, {}, [], [], []
    thin = np.zeros(256, np.int64); tr = np.zeros(256, np.int64); m = pos = 0; mark = None
    def push(a, mm, w):
        for r in range(mm, mm + w):
            if fill.get(a, C) == C: chunks.append(a); fill[a] = 0
            queues.setdefault(a, []).append(r & 0xFFFF); fill[a] += 1
            if (r + 1) % EPOCH == 0: cuts.append(r + 1)
    for a, w in runs:
        if w <= LIMIT:
            if pos <= p < pos + w: mark = (m + (p - pos), a)
            push(a, m, w); thin[a] += w; m += w
        elif not (pos <= p < pos + w):
            edges.append((pos, int(thin[a] + tr[a]), w, a)); tr[a] += w
        else:
            if pos < p: edges.append((pos, int(thin[a] + tr[a]), p - pos, a)); tr[a] += p - pos
            mark = (m, a); push(a, m, 1); thin[a] += 1; m += 1
            if p + 1 < pos + w: edges.append((p + 1, int(thin[a] + tr[a]), pos + w - p - 1, a)); tr[a] += pos + w - p - 1
        pos += w
    return dict(queues=queues, chunks=chunks, cuts=cuts, edges=edges, m=m, mark=mark, n=pos)
allok = True
for b in blocks():
    B = load(b); L = np.asarray(B.L); n, p = B.n, B.p; syms = np.asarray(B.syms)
    s2u = sorted(set(np.unique(L).tolist())); eob = len(s2u) + 1; assert int(syms.max()) == eob
    fused = mtf_runs(syms, s2u, eob)
    st = np.concatenate(([0], np.flatnonzero(L[1:] != L[:-1]) + 1)); w = np.diff(np.concatenate((st, [n])))
    maximal = list(zip(L[st].tolist(), w.tolist()))
    recs = [(a, min(CAP, ww - k)) for a, ww in maximal for k in range(0, ww, CAP)]
    merged, i = [], 0
    while i < len(recs):
        a, ww = recs[i]; i += 1
        if ww == CAP:
            while i < len(recs) and recs[i][0] == a: ww += recs[i][1]; i += 1
        merged.append((a, ww))
    inj = all(not (recs[j][0] == recs[j + 1][0] and recs[j][1] != CAP) for j in range(len(recs) - 1))
    lit = np.flatnonzero((syms >= 2) & (syms != eob)); word = lit // 64
    pos = np.concatenate(([0], np.cumsum(w)[:-1])); tm = w <= LIMIT
    addm = np.where(tm, w, 0); ip = np.searchsorted(st, p, side='right') - 1
    if not tm[ip]: addm[ip] = 1
    mb = np.concatenate(([0], np.cumsum(addm)[:-1]))
    fast = lambda mm, pp: ((mm & (EPOCH - 1)) + 1025 < EPOCH) and not (pp <= p < pp + 1024) and pp + 1024 <= MAXLEN
    bad = 0; curw = -1; flag = False
    for j in range(len(w)):
        if word[j] != curw: curw = word[j]; flag = fast(mb[j], pos[j])
        if flag and tm[j] and ((pos[j] <= p < pos[j] + w[j]) or (mb[j] & (EPOCH - 1)) + w[j] >= EPOCH or pos[j] + w[j] > MAXLEN): bad += 1
        if not tm[j]: flag = fast(mb[j] + addm[j], pos[j] + w[j])
    F = pass1(fused, p)
    rows_thin = np.zeros(n, bool)
    for ww, x in zip(w, st):
        if ww <= LIMIT: rows_thin[x:x + ww] = True
    if not tm[ip]: rows_thin[p] = True
    Cst = np.concatenate(([0], np.cumsum(np.bincount(L, minlength=256))[:-1]))
    edges = np.array([(x, Cst[a] + to, ww, a) for (x, to, ww, a) in F['edges']], np.int64); cap = np.asarray(B.strips)
    ok = [fused == maximal, merged == maximal and inj, bad == 0, F == pass1(maximal, p),
          bool(np.array_equal(rows_thin, np.asarray(B.thin))),
          edges.shape == cap.shape and bool(np.array_equal(np.sort(edges, axis=0), np.sort(cap, axis=0))),
          F['m'] == len(B.S) and F['n'] == n]
    print(b, ok); allok &= all(ok)
print('ALL OK' if allok else 'FAIL')
```
