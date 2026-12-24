#!/usr/bin/env python3
"""fj1_check.py: independent adversarial check of INV1 front-joint FJ1 (co-issued Huffman batch + #3940 literal step).

Build-free: Python 3 + numpy on the shared captures, the real bzip2 headers of the two capture corpora, and the
recorded i9 stage counters. Compiles nothing. Sections (each prints its evidence class):

  A. Reproduce the inventor's PRICED numbers from research/cost-map/results/i9-prices.json (pin 3271d52f).
  B. Real-table batch trace (own LUT-count builder and own decode_run replay, cross-checked against
     huff_model.root_lut): per batch, the symbols it stages and the literals among them; chunk flushes
     (CHUNK_STOP 1000); literals whose run cannot be closed one batch behind; the literal-step trip count
     a batch and what branch predictors make of it; a fixed-F lagging schedule (fused share, guard flips).
  C. Exactness probes: symbol 256 (staged as 0 in the 1 KiB chunk, 255 in SymBuf.bytes), the nsym gates
     (MIN_SHARE, sym_open_compact) and the lag invariant.
  D. Corrected charge: fusable Huffman = the batch only (measured 7-cycle chain), front work in fused-domain
     uops (Skylake un-laminates the four indexed vpshufb), register pressure with the step's temporaries,
     control, L1d, gate waste; ceiling at the 4-wide uop floor and the realistic range; held-out.

    python3 fj1_check.py            # prints every section; writes ./out/fj1_check.json

Pins: decoder origin/master 10ffe9de12b6 (src/huff.rs decode_run, CHUNK_STOP 1000, block.rs SymBuf);
#3940 head 3e28f5db (src/runs/ranks.rs front: Pass 1 bitmaps then Pass 2 literal loop; gates
MIN_SHARE 25, MAX_LITERALS 16, pos256, sym_open_compact); captures per ../../../captures/MANIFEST.json.
"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[5]
sys.path.insert(0, str(HERE.parents[2] / "captures"))
sys.path.insert(0, str(HERE))
from load import blocks, load  # noqa: E402
from huff_headers import bitstring, find_all, parse, BLOCK, EOS  # noqa: E402  (format parser only)
from huff_model import canonical, root_lut  # noqa: E402  (root_lut used only as a cross-check)

G, LUT_BITS, CHUNK_STOP = 50, 10, 1000
GHZ, MISS_NS = 4.9, 3.65
MISS_CYC = MISS_NS * GHZ
BAR = 10.58
OUT = {}


def sec(t):
    print(f"\n=== {t}")


# ---------------------------------------------------------------- A. inventor's numbers, reproduced
sec("A. inventor's PRICED inputs reproduced (i9-prices.json stage_counters_i9.default.10t_direct)")
P = json.loads((REPO / "research/cost-map/results/i9-prices.json").read_text())
ST = P["stage_counters_i9"]["default"]["10t_direct"]["stages"]


def stage(nm):
    s = ST[nm]
    return dict(ins=s["insns_x4_med"] / 4, cyc=s["cycles_x4_med"] / 4, miss=s["br_misses_x4_med"] / 4,
                ms=s["ms_x4"]["median"] / 4)


H, M, P1 = stage("huffman_scan"), stage("mtf_rle2"), stage("pass1")
LIT = 15_141_602
SYMS = P["counts_x1"]["huff_syms"]
for nm, s in (("huffman_scan", H), ("mtf_rle2", M), ("pass1", P1)):
    nm_c = s["cyc"] - s["miss"] * MISS_CYC
    print(f"  {nm:13s} {s['ms']:7.3f} ms  {s['ins']/1e6:6.1f}M insns  {s['cyc']/1e6:6.1f}M cycles  "
          f"misses {s['miss']/1e6:.3f}M  insn-IPC outside mispredicts {s['ins']/nm_c:.2f}")
FR_MS = 1.397 * M["ms"]                      # inventor's derivation (VM front-ranks/front 1.397)
FR_INS = 37.3 * LIT                          # inventor's hand count (35-39 a literal)
FR_MISS = 0.08 * LIT
FR_CYC = FR_MS * GHZ * 1e6
FR_NM = FR_CYC - FR_MISS * MISS_CYC          # front-ranks non-mispredict cycles
print(f"  front-ranks (UNKNOWN, derived): {FR_MS:.1f} ms, {FR_INS/1e6:.0f}M insns, {FR_MISS/1e6:.2f}M misses, "
      f"insn-IPC outside mispredicts {FR_INS/FR_NM:.2f}")
LOOKUPS = SYMS / 2.08
BATCHES = 0.932 * LOOKUPS / 4
HB_CYC = 29 * BATCHES                         # 7 cycles a lookup on the bit-buffer chain, 29 a batch
HB_INS = 72 * BATCHES
HB_UOPS = 74 * BATCHES
print(f"  batches {BATCHES/1e6:.3f}M; batch chain {HB_CYC/1e6:.1f}M cycles = {HB_CYC/H['cyc']:.1%} of huffman_scan "
      f"cycles (inventor's fusable share 1-sf = 75%); batch insns {HB_INS/1e6:.1f}M = {HB_INS/H['ins']:.1%} of its insns")
OUT["A"] = dict(H=H, M=M, P1=P1, FR_MS=FR_MS, batches=BATCHES, batch_cycle_share=HB_CYC / H["cyc"],
                batch_insn_share=HB_INS / H["ins"])


# ---------------------------------------------------------------- B. real-table batch trace
def lut_counts(lens, eob):
    """Own B=10 K<=3 root-entry symbol counts (src/huff.rs fill_lut/fill_triples rule): whole codes inside the
    10-bit window, at most 3, none the end symbol, none 256, none longer than 10 bits; 0 = slow entry."""
    lens = list(map(int, lens))
    code = canonical(lens)
    fs = np.full(1 << LUT_BITS, -1, dtype=np.int64)
    fl = np.zeros(1 << LUT_BITS, dtype=np.int64)
    for s, (c, ln) in enumerate(zip(code, lens)):
        if 0 < ln <= LUT_BITS:
            lo = c << (LUT_BITS - ln)
            fs[lo:lo + (1 << (LUT_BITS - ln))] = s
            fl[lo:lo + (1 << (LUT_BITS - ln))] = ln
    ok = (fs >= 0) & (fs != eob) & (fs <= 255)
    p = np.arange(1 << LUT_BITS)
    cnt = np.where(ok, 1, 0)
    used = np.where(ok, fl, 0)
    alive = ok.copy()
    for _ in range(2):
        rest = LUT_BITS - used
        q = (p << used) & ((1 << LUT_BITS) - 1)
        s2, l2 = fs[q], fl[q]
        step = alive & (rest > 0) & (s2 >= 0) & (s2 != eob) & (s2 <= 255) & (l2 <= rest)
        cnt = cnt + step
        used = used + np.where(step, l2, 0)
        alive = step
    return cnt


def prefixes(sl, sc):
    """the next 10 bits at every symbol start, from the concatenated codes"""
    n = len(sl)
    v = np.zeros(n, dtype=np.int64)
    h = np.zeros(n, dtype=np.int64)
    for j in range(12):
        idx = np.minimum(np.arange(n) + j, n - 1)
        m = h < LUT_BITS
        if j > 0:
            m &= (np.arange(n) + j) < n
        v = np.where(m, (v << sl[idx]) | sc[idx], v)
        h = np.where(m, h + sl[idx], h)
    v = np.where(h >= LUT_BITS, v >> np.maximum(h - LUT_BITS, 0), v << np.maximum(LUT_BITS - h, 0))
    return v & ((1 << LUT_BITS) - 1)


def trace(syms, h):
    """Mirror Huff::decode_run over the coalesced runs: batches (4 lookups while >= 12 symbols remain in the
    run; single-symbol tables 5 while >= 5), tails, ck/flush at CHUNK_STOP. Returns batch windows, flushes."""
    n = len(syms)
    alpha = h["alpha"]
    eob = alpha - 1
    ng = h["ng"]
    lens = h["lens"]
    sel = h["sel"]
    gsel = np.repeat(sel, G)[:n]
    sl = np.empty(n, dtype=np.int64)
    sc = np.empty(n, dtype=np.int64)
    cnts, multi = [], []
    for t in range(ng):
        code = np.asarray(canonical(list(map(int, lens[t]))), dtype=np.int64)
        m = gsel == t
        sl[m] = lens[t][syms[m]]
        sc[m] = code[syms[m]]
        c = lut_counts(lens[t], eob)
        ref = root_lut(list(map(int, lens[t])), eob)[0]
        assert np.array_equal(c, ref), "own LUT counts differ from huff_model.root_lut"
        cnts.append(c)
        multi.append(bool((c >= 2).any()))
    pre = prefixes(sl, sc)
    runs = []
    g0 = 0
    for g in range(1, len(sel) + 1):
        if g == len(sel) or sel[g] != sel[g0]:
            runs.append((int(sel[g0]), g0, g - g0))
            g0 = g
    bstart, bend, flush_at = [], [], []
    look = dict(batch=0, tail=0)
    ck = 0
    for t, g, ngr in runs:
        i = g * G
        if i >= n:
            break
        rem = min(ngr * G, n - i)
        cnt = cnts[t]
        most, steps = (12, 4) if multi[t] else (5, 5)
        while rem >= most:
            s0 = i
            for _ in range(steps):
                c = int(cnt[pre[i]]) if multi[t] else 1
                if c == 0:
                    c = 1
                i += c
                rem -= c
                ck += c
                look["batch"] += 1
            bstart.append(s0)
            bend.append(i)
            if ck > CHUNK_STOP:
                flush_at.append(i)
                ck = 0
        while rem >= 3:
            c = int(cnt[pre[i]]) or 1
            i += c
            rem -= c
            ck += c
            look["tail"] += 1
        while rem > 0:
            i += 1
            rem -= 1
            ck += 1
            look["tail"] += 1
        if ck > CHUNK_STOP:
            flush_at.append(i)
            ck = 0
    flush_at.append(n)                         # EOB flush
    return np.array(bstart), np.array(bend), np.array(flush_at), look


def local_pred(seq, hbits):
    """mispredicts of a loop-exit branch whose trip count per instance is seq[k], under a local-history
    two-level predictor (pattern of the branch's last `hbits` outcomes -> 2-bit counter). Outcome per
    instance: taken (continue) seq[k] times, then not taken (exit)."""
    table = np.full(1 << hbits, 2, dtype=np.int8)
    hist = 0
    mask = (1 << hbits) - 1
    miss = 0
    for c in seq:
        for j in range(int(c) + 1):
            out = 1 if j < c else 0
            ctr = table[hist]
            pred = 1 if ctr >= 2 else 0
            miss += pred != out
            if out:
                table[hist] = min(3, ctr + 1)
            else:
                table[hist] = max(0, ctr - 1)
            hist = ((hist << 1) | out) & mask
    return miss


sec("B. real-table batch trace on the 16 captures (own LUT counts == huff_model.root_lut; replay of decode_run)")
corp = {"x1": REPO / "corpora/wikidata.bz2", "dev": REPO / "corpora/pic-distinct-dev.bz2"}
hdrs = {}
for tag, path in corp.items():
    bits = bitstring(path)
    starts = find_all(bits, BLOCK)
    hdrs[tag] = [parse(bits, p) for p in starts]
    del bits
rows = []
pool = {}
for b in blocks():
    tag = b[0]
    B = load(b)
    syms_all = np.asarray(B.syms, dtype=np.int64)
    h = next(x for x in hdrs[tag] if x["crc"] == B.meta["crc"])
    assert h["alpha"] == int(syms_all.max()) + 1
    bs, be, fl, look = trace(syms_all, h)
    eob = h["alpha"] - 1
    nsym = len(syms_all) - 1                      # EOB excluded (it is the last symbol)
    is_lit = (syms_all[:nsym] >= 2)
    lit_pos = np.flatnonzero(is_lit)
    nxt = np.append(lit_pos[1:], nsym)            # the position that closes each literal's run
    # literals a batch window, and how many of a batch's literals can be closed one batch behind
    cum = np.concatenate([[0], np.cumsum(is_lit)])
    lits_b = cum[be] - cum[bs]
    # one batch behind (SymLag): while batch k issues, the front may close literal j only if its successor
    # (the next literal, or EOB) lies below batch k-1's end, i.e. already staged
    close_b = np.searchsorted(nxt, be, side="left")    # literals closable once batch k is staged
    trip = np.diff(np.concatenate([[0], close_b]))      # steps the front can run while batch k+1 issues
    # literals whose successor is NOT in the same batch window as themselves: they wait a further batch
    bidx = np.searchsorted(be, lit_pos, side="right")   # batch window holding the literal (index into bs/be)
    in_batch = bidx < len(be)
    succ_later = np.mean(nxt[in_batch] >= be[bidx[in_batch]])
    # word granularity: successor in a later 64-symbol word
    succ_word = np.mean((nxt // 64) != (lit_pos // 64))
    # SymBuf exists only up to the last flush: lag behind the decoder when reading SymBuf
    fl_sorted = np.sort(fl)
    lag_syms = np.mean(be - np.where(np.searchsorted(fl_sorted, be, side="right") > 0,
                                     fl_sorted[np.maximum(np.searchsorted(fl_sorted, be, side="right") - 1, 0)], 0))
    row = dict(block=f"{tag}-b{b[1]}", tag=tag, nsym=nsym, lits=int(len(lit_pos)), batches=len(bs),
               lookups=look["batch"] + look["tail"], batch_lookups=look["batch"], flushes=len(fl),
               batch_syms=int((be - bs).sum()), lits_in_batches=int(lits_b.sum()),
               lits_b_mean=float(lits_b.mean()), lits_b_sd=float(lits_b.std()),
               trip_mean=float(trip.mean()), trip_sd=float(trip.std()),
               trip_mode_share=float(np.bincount(trip).max() / len(trip)),
               succ_later_batch=float(succ_later), succ_later_word=float(succ_word),
               mean_lag_to_last_flush=float(lag_syms), max256=int(h["alpha"] == 258 and bool((syms_all == 256).any())),
               alpha=int(h["alpha"]))
    # branch predictors on the variable trip count (exit of the literal-step loop each batch)
    row["miss_local8"] = local_pred(trip, 8) / len(trip)
    row["miss_local16"] = local_pred(trip, 16) / len(trip)
    # in-sample oracle: predict the trip count from the previous two (most frequent value given them)
    keyprev = trip[:-2] * 64 + trip[1:-1]
    best = {}
    for kk, c in zip(keyprev, trip[2:]):
        best.setdefault(int(kk), {}).setdefault(int(c), 0)
        best[int(kk)][int(c)] += 1
    hit = sum(max(v.values()) for v in best.values())
    row["miss_oracle2"] = 1 - hit / max(1, len(trip) - 2)
    # fixed-F lagging schedule reading flushed SymBuf: supply = literals closable below the last flush;
    # the front runs F steps a batch while supply allows (guard flips counted), the rest drains at the end
    rate = len(lit_pos) / max(1, len(bs))
    # a literal is closable from SymBuf once the bitmap word holding its successor is complete (the step's
    # seek!/count! read that word): 64*(word(nxt)+1) <= flushed end, or the block has ended
    need = np.where(nxt >= nsym, nsym + 1, 64 * (nxt // 64 + 1))
    need_sorted = np.maximum.accumulate(need)              # literals are closed in order
    for F in (int(np.floor(rate)), int(np.ceil(rate))):
        done, flips, starve_prev, fed = 0, 0, False, 0
        sup_at = np.searchsorted(need_sorted, np.where(fl_sorted >= nsym, nsym + 1, fl_sorted), side="right")
        fi = 0
        avail = 0
        for k in range(len(bs)):
            while fi < len(fl_sorted) and fl_sorted[fi] <= bs[k]:
                avail = int(sup_at[fi])
                fi += 1
            starve = avail - done < F
            flips += starve != starve_prev
            starve_prev = starve
            if not starve:
                done += F
                fed += 1
        row[f"fixed{'lo' if F == int(np.floor(rate)) else 'hi'}"] = dict(F=F, fused_share=done / len(lit_pos),
                                                                        guard_flips=flips,
                                                                        fed_batches=fed / len(bs))
    rows.append(row)
    for kk in ("nsym", "lits", "batches", "lookups", "batch_lookups", "flushes", "batch_syms", "lits_in_batches"):
        pool.setdefault(tag, {}).setdefault(kk, 0)
        pool[tag][kk] += row[kk]
    print(f"  {row['block']:9s} syms {nsym:7d} lits {len(lit_pos):7d} batches {len(bs):6d} sym/lookup "
          f"{nsym/row['lookups']:.3f} batch-share {look['batch']/row['lookups']:.3f} lits/batch "
          f"{row['lits_b_mean']:.2f}+-{row['lits_b_sd']:.2f} trip(1-behind) {row['trip_mean']:.2f}+-{row['trip_sd']:.2f} "
          f"mode {row['trip_mode_share']:.2f} | succ in a later batch {succ_later:.3f}, later word {succ_word:.3f} | "
          f"exit misses/batch local8 {row['miss_local8']:.2f} local16 {row['miss_local16']:.2f} oracle2 "
          f"{row['miss_oracle2']:.2f} | flushes {len(fl)} | fixed F={row['fixedlo']['F']}: fused "
          f"{row['fixedlo']['fused_share']:.3f} flips {row['fixedlo']['guard_flips']}; F={row['fixedhi']['F']}: "
          f"fused {row['fixedhi']['fused_share']:.3f} flips {row['fixedhi']['guard_flips']}")
for tag in ("x1", "dev"):
    sel = [r for r in rows if r["tag"] == tag]
    pt = pool[tag]
    wsum = lambda k: sum(r[k] * r["batches"] for r in sel) / pt["batches"]
    summ = dict(sym_per_lookup=pt["nsym"] / pt["lookups"], batch_share=pt["batch_lookups"] / pt["lookups"],
                syms_per_batch=pt["batch_syms"] / pt["batches"], lits_per_batch=pt["lits_in_batches"] / pt["batches"],
                syms_per_lit=pt["nsym"] / pt["lits"],
                miss_local8=wsum("miss_local8"), miss_local16=wsum("miss_local16"), miss_oracle2=wsum("miss_oracle2"),
                succ_later_batch=sum(r["succ_later_batch"] * r["lits"] for r in sel) / pt["lits"],
                fused_lo=sum(r["fixedlo"]["fused_share"] * r["lits"] for r in sel) / pt["lits"],
                fused_hi=sum(r["fixedhi"]["fused_share"] * r["lits"] for r in sel) / pt["lits"],
                flips_per_block_hi=sum(r["fixedhi"]["guard_flips"] for r in sel) / len(sel),
                fed_batches_hi=sum(r["fixedhi"]["fed_batches"] * r["batches"] for r in sel) / pt["batches"],
                any256=any(r["max256"] for r in sel), max_alpha=max(r["alpha"] for r in sel))
    OUT.setdefault("B", {})[tag] = summ
    print(f"  POOL {tag}: sym/lookup {summ['sym_per_lookup']:.3f} batch-share {summ['batch_share']:.3f} "
          f"syms/batch {summ['syms_per_batch']:.2f} lits/batch {summ['lits_per_batch']:.2f} syms/lit "
          f"{summ['syms_per_lit']:.3f}; successor beyond the literal's own batch {summ['succ_later_batch']:.3f}; "
          f"variable-trip exit mispredicts a batch: local-8 {summ['miss_local8']:.2f}, local-16 "
          f"{summ['miss_local16']:.2f}, in-sample oracle(2 prev) {summ['miss_oracle2']:.2f}; fixed-F fused share "
          f"floor(rate) {summ['fused_lo']:.3f}, ceil(rate) {summ['fused_hi']:.3f} (guard flips {summ['flips_per_block_hi']:.0f} a block, "
          f"batches carrying front work {summ['fed_batches_hi']:.3f}); "
          f"symbol 256 present: {summ['any256']} (max alpha {summ['max_alpha']})")
OUT["B_rows"] = rows


# ---------------------------------------------------------------- C. exactness probes
sec("C. exactness probes")


def ref_runs(syms16, used):
    """bzip2 inverse MTF + RLE2 on u16 symbols (EOB = len(used)+1 ends the block)"""
    lst = list(used)
    runs = []
    cur, w = lst[0], 0
    i = 0
    eob = len(used) + 1
    while i < len(syms16):
        s = int(syms16[i])
        if s == eob:
            break
        if s <= 1:
            k = acc = 0
            while i < len(syms16) and int(syms16[i]) <= 1:
                acc += (int(syms16[i]) + 1) << k
                k += 1
                i += 1
            w += acc
            continue
        if w:
            runs.append((cur, w))
        c = lst.pop(s - 1)
        lst.insert(0, c)
        cur, w = c, 1
        i += 1
    if w:
        runs.append((cur, w))
    return runs


# a 256-byte alphabet; the MTF index 255 (symbol 256) occurs once byte 255's list position reaches 255
used = list(range(256))
seq = [2 + k for k in range(254)] + [0, 1] + [256, 0] + [3, 257]   # literals, a run, symbol 256, its run, EOB
truth = ref_runs(seq, used)
staged_chunk = [0 if s == 256 else s for s in seq]                 # huff.rs: a 256 is staged as 0 in the chunk
symbuf_bytes = [255 if s == 256 else s for s in seq]               # block.rs append_chunk: 255 + pos256 entry
r_chunk = ref_runs(staged_chunk, used)
r_symbuf = ref_runs(symbuf_bytes, used)
print(f"  symbol 256 probe: reference {len(truth)} runs; read from the staged chunk {len(r_chunk)} runs, equal "
      f"{r_chunk == truth}; read from SymBuf.bytes {len(r_symbuf)} runs, equal {r_symbuf == truth}")
diff_i = next(i for i, (a, b_) in enumerate(zip(truth, r_symbuf)) if a != b_)
print(f"    first divergence (SymBuf read) at run {diff_i}: reference {truth[diff_i]} vs {r_symbuf[diff_i]}; "
      f"#3940's try_front declines this block (pos256 non-empty); FJ1's stated gates do not")
OUT["C"] = dict(sym256_chunk_equal=r_chunk == truth, sym256_symbuf_equal=r_symbuf == truth,
                captures_with_256=OUT["B"]["x1"]["any256"] or OUT["B"]["dev"]["any256"])
# nsym gates: MIN_SHARE (nsym*25 < max_len declines), sym_open_compact ((nsym+1)*100 >= 32*max_len declines)
import csv  # noqa: E402
bc = [r for r in csv.DictReader(open(REPO / "research/cost-map/results/block-costs.tsv"), delimiter="\t")
      if r["is_open"] == "1"]
over16 = [int(r["block"]) for r in bc if int(r["mtf_runs"]) * 100 > 900_000 * 16]
print(f"  x1 Open blocks: records over 16% of max_len {len(over16)} {over16} (MAX_LITERALS upper bound); "
      f"MIN_SHARE declines {sum(int(r['huff_syms'])*25 < 900_000 for r in bc)}; sym_open_compact declines "
      f"{sum((int(r['huff_syms'])+1)*100 >= 900_000*32 for r in bc)}")


# ---------------------------------------------------------------- D. corrected charge
sec("D. corrected charge (x1 ms; uops = fused-domain issue slots; 4 a cycle on the i9's Skylake core)")
lp = OUT["B"]["x1"]
# measured counts scaled to x1: batches from the published 93.2%/2.08 (the replay agrees within the table model)
NB = BATCHES
# Huffman batch: fusable separate time = the chain (29 cycles); optimistic: the VM's 54% of decode_runs
HB_SEP = {"central": 29 * NB, "optimistic": 0.54 * (1 - 0.086) * H["cyc"]}  # VM batch share of decode_runs
# front-ranks: insns x uops/insn. Skylake un-laminates indexed 3-operand VEX load-ops (L199): the shipped MTF
# hot path is 25 insns / 31 uops (llvm-mca, journal 2026-12-19-hot-loop-chain-mtf-front.md section 2).
RHO = {"floor": 1.10, "central": 1.13, "high": 1.24}
FRMS = {"lo": 37.0, "central": FR_MS, "hi": 48.0}
# register pressure: Huffman's batch holds 14 of 15 GPRs (journal 2026-12-19-hot-loop-chain-huffman.md
# section 3: a 15th spills data_len and r.buf); the hot literal step needs 7 carried (w, tz, after, spw, steps,
# q, low) + 5 temporaries (s, c, t2, total, cur): 26 live against 15, 11 over. Swapping 11 registers once a
# batch (one group of steps a batch, so the group overlaps the batch's chain inside the 224-entry ROB) is
# 22 uops a batch = 4.0 a literal: the floor. Central 6.0, high 8.5 (front state through memory, folded
# where possible; compiler allocation). The inventor's 2.76 counts the 7 carried registers only.
EX = {"floor": 4.0, "inventor": 2.76 + 1.0, "central": 6.0, "high": 8.5}
CTRL = 2 * NB                                 # per-batch guard + cursor (fixed-F schedule)


def saving(fr_ms, rho, ex, xu, hb_sep, fused_share=1.0, l1=0.0, pred=0.0, waste=0.0, ctl_miss=0.0, fed=1.0,
           fr_miss=None):
    """separate minus fused cycles of the replaced work, x1 ms. Separate: the batch chain (x fed, the batches
    that carry front work) + front-ranks' non-mispredict cycles (x fused_share). Fused: their uops + extras at
    xu uops a cycle; mispredicts are charged on both sides (they cancel) except the sharing increment and any
    new control mispredicts."""
    frm = FR_MISS if fr_miss is None else fr_miss
    f_nm = (fr_ms * GHZ * 1e6 - frm * MISS_CYC) * fused_share
    u = HB_UOPS * fed + FR_INS * rho * fused_share + ex * LIT * fused_share + CTRL
    sep = hb_sep * fed + f_nm
    fz = u / xu + ctl_miss * MISS_CYC + pred * frm * fused_share * MISS_CYC
    return (sep - fz) / GHZ / 1e6 - l1 - waste, u


ceil_c, u_c = saving(FRMS["central"], RHO["central"], EX["floor"], 4.0, HB_SEP["central"])
# low end: front-ranks issue-bound (its own uops fill 4 a cycle: no idle slots), so only the batch's slack is left
ceil_lo = ((4 * 29 - 74) * NB / 4 - (EX["floor"] * LIT + CTRL) / 4) / GHZ / 1e6
ceil_mtf = ceil_lo + (4 - 3.78) * (FR_MS * GHZ * 1e6 - FR_MISS * MISS_CYC) / 4 / GHZ / 1e6
ceil_hi, _ = saving(FRMS["hi"], RHO["floor"], EX["floor"], 4.0, HB_SEP["optimistic"])
# tails (6.8% of lookups, latency-bound scalar loops) as extra fusable slack in the optimistic ceiling
tails_ms = (0.068 * LOOKUPS * 9 - 0.068 * LOOKUPS * 15 / 4) / GHZ / 1e6
print(f"  separate fusable time: batch chain {HB_SEP['central']/1e6:.1f}M cycles (optimistic {HB_SEP['optimistic']/1e6:.1f}M); "
      f"front-ranks non-miss {(FR_MS*GHZ*1e6 - FR_MISS*MISS_CYC)/1e6:.1f}M cycles at {FR_INS*RHO['central']/(FR_MS*GHZ*1e6 - FR_MISS*MISS_CYC):.2f} uops/cycle")
print(f"  idle issue slots: batch {(4*29-74)*NB/4/GHZ/1e6:.2f} ms; front-ranks {(4*(FR_MS*GHZ*1e6-FR_MISS*MISS_CYC) - FR_INS*RHO['central'])/4/GHZ/1e6:.2f} ms "
      f"(uops/insn {RHO['central']}); together the most any interleave can fill")
print(f"  slack decomposition at the 4-wide floor: batch {(4*29-74)*NB/4/GHZ/1e6:.2f} + front-ranks "
      f"{(4*(FR_MS*GHZ*1e6-FR_MISS*MISS_CYC) - FR_INS*RHO['central'])/4/GHZ/1e6:.2f} (UNKNOWN; the shipped front at "
      f"~3.78 uops/cycle would leave {(4-3.78)*(FR_MS*GHZ*1e6-FR_MISS*MISS_CYC)/4/GHZ/1e6:.2f}) - extras "
      f"{(EX['floor']*LIT + CTRL)/4/GHZ/1e6:.2f} ms")
print(f"  CEILING (4 uops a cycle, every overhead at its floor, batch-only, extra {EX['floor']} uops a literal): "
      f"{ceil_c:.1f} ms [{ceil_lo:.1f}, {ceil_hi + tails_ms:.1f}] (lo: front-ranks issue-bound, only the batch's slack; "
      f"{ceil_mtf:.1f} if it idles like the shipped front at 3.78; hi: 48 ms, 1.10 uops/insn, 54% batch share, tails "
      f"{tails_ms:.1f} ms)")
# what the inventor's model credits beyond physical issue: its IPC 4.0 is instructions; the front's uops/insn
inv_u = (0.75 * H["ins"] + FR_INS + (2.76 + 1.0) * LIT)
print(f"  inventor's ceiling issues {inv_u/1e6:.0f}M instructions at 4.0 a cycle; in uops that is "
      f"{(0.75*H['ins']*74/72 + FR_INS*RHO['central'] + 3.76*LIT)/(inv_u/4):.2f} uops a cycle (> 4 is not issuable); "
      f"it also fuses sf=0 (table builds, boundaries, mispredict recovery) and 75% of Huffman, not the 47% batch")
# decomposition of the inventor's 23.4 ms into the corrections (x1 ms, 4 slots a cycle, overheads at floor)
inv_sep = H["cyc"] + FR_CYC
inv0 = (inv_sep - ((H["ins"] + FR_INS + 3.76 * LIT) / 4 + (H["miss"] + FR_MISS) * MISS_CYC)) / GHZ / 1e6
fnm = FR_MS * GHZ * 1e6 - FR_MISS * MISS_CYC
d1 = (HB_CYC + fnm - (HB_INS + FR_INS + 3.76 * LIT) / 4) / GHZ / 1e6
d2 = (HB_CYC + fnm - (HB_UOPS + FR_INS * RHO["central"] + 3.76 * LIT) / 4) / GHZ / 1e6
d3 = (HB_CYC + fnm - (HB_UOPS + FR_INS * RHO["central"] + EX["floor"] * LIT + CTRL) / 4) / GHZ / 1e6
print(f"  decomposition: inventor (all of Huffman fused, sf 0, instructions as issue slots) {inv0:.1f}; fused Huffman = "
      f"the batch (81.1M cycles, 201.4M insns) {d1:.1f}; + issue slots are fused-domain uops (front {RHO['central']} a "
      f"insn, batch 74/72) {d2:.1f}; + the step's temporaries in the register count and a per-batch guard {d3:.1f} ms")
# the front-ranks uops a literal at which the ceiling equals the bar
for frm_ms in (FRMS["central"], FRMS["hi"]):
    f_nm = frm_ms * GHZ * 1e6 - FR_MISS * MISS_CYC
    u_f = 4 * (HB_SEP["central"] + f_nm - BAR * GHZ * 1e6) - HB_UOPS - EX["floor"] * LIT - CTRL
    print(f"  ceiling = bar when front-ranks issues {u_f/LIT:.1f} fused uops a literal (at {frm_ms:.1f} ms); inventor's hand "
          f"count 37.3 insns = {37.3*RHO['central']:.1f} uops at {RHO['central']}, VM-ratio count 39.5 insns = "
          f"{39.5*RHO['central']:.1f}")
c_hm, _ = saving(FRMS["central"], RHO["central"], EX["floor"], 4.0, HB_SEP["central"], fr_miss=M["miss"] + 0.75e6)
print(f"  ceiling with front-ranks at its high mispredict count (1.84M): {c_hm:.1f} ms")
# bar-clearing rate with every overhead at its floor
lo, hi = 2.5, 6.0
for _ in range(60):
    mid = (lo + hi) / 2
    v, _ = saving(FRMS["central"], RHO["central"], EX["floor"], mid, HB_SEP["central"])
    lo, hi = (lo, mid) if v >= BAR else (mid, hi)
print(f"  bar-clearing rate with every overhead at its floor: {hi:.2f} uops a cycle")
OUT.setdefault("D", {})["bar_rate_all_floors"] = hi
# the inventor's IPC (instructions a cycle) thresholds read in fused-domain uops, and what this model gives there
ins_f = HB_INS + FR_INS + EX["central"] * LIT + CTRL
uop_f = HB_UOPS + FR_INS * RHO["central"] + EX["central"] * LIT + CTRL
for ipc in (2.9, 3.31, 4.0):
    xu = ipc * uop_f / ins_f
    v, _ = saving(FRMS["central"], RHO["central"], EX["central"], xu, HB_SEP["central"], 0.98, 1.0, 0.05, 0.45, 0.0,
                  OUT["B"]["x1"]["fed_batches_hi"])
    print(f"  inventor's IPC {ipc} = {xu:.2f} uops a cycle for the fused body ({uop_f/ins_f:.3f} uops an insn): "
          f"saving here {v:.1f} ms (central charges)")
    OUT.setdefault("D", {})[f"at_inventor_ipc_{ipc}"] = [xu, v]
real = {}
fedc = OUT["B"]["x1"]["fed_batches_hi"]
for lab, xu, ex, fs, l1, pred, ctl, fed in (("low", 3.3, EX["high"], lp["fused_lo"], 2.0, 0.10, 0.0, 1.0),
                                             ("central", 3.5, EX["central"], 0.98, 1.0, 0.05, 0.0, fedc),
                                             ("high", 3.7, EX["floor"], 1.0, 0.5, 0.0, 0.0, 1.0)):
    v, _ = saving(FRMS["central"], RHO["central"], ex, xu, HB_SEP["central"], fs, l1, pred, 0.45, ctl, fed)
    real[lab] = v
    print(f"  realistic {lab:7s}: {xu} uops/cycle sustained, extra {ex} uops/lit, fused share {fs:.3f}, batches fed "
          f"{fed:.3f}, L1d {l1} ms, predictor +{pred:.0%}, gate waste 0.45 ms: {v:5.1f} ms")
# the stated design (one batch behind, variable trip count) adds a mispredicted loop exit most batches
miss_b = lp["miss_local16"]
v_var, _ = saving(FRMS["central"], RHO["central"], EX["central"], 3.5, HB_SEP["central"], 1.0, 1.0, 0.05, 0.45,
                  miss_b * NB)
print(f"  as stated (SymLag one batch behind, variable trip): +{miss_b:.2f} exit mispredicts a batch x {NB/1e6:.2f}M "
      f"= {miss_b*NB*MISS_NS/1e6:.1f} ms -> realistic central {v_var:.1f} ms")
# bar-clearing sustained uop rate at the central charges
for lab, ex in (("floor extras", EX["floor"]), ("central extras", EX["central"])):
    lo, hi = 2.5, 6.0
    for _ in range(60):
        mid = (lo + hi) / 2
        v, _ = saving(FRMS["central"], RHO["central"], ex, mid, HB_SEP["central"], 1.0, 1.0, 0.05, 0.45)
        lo, hi = (lo, mid) if v >= BAR else (mid, hi)
    be_lo, be_hi = 2.0, 6.0
    for _ in range(60):
        mid = (be_lo + be_hi) / 2
        v, _ = saving(FRMS["central"], RHO["central"], ex, mid, HB_SEP["central"], 1.0, 1.0, 0.05, 0.45)
        be_lo, be_hi = (be_lo, mid) if v >= 0 else (mid, be_hi)
    print(f"  {lab}: break-even {be_hi:.2f} uops/cycle, bar-clearing {hi:.2f} uops/cycle (the core issues at most 4)")
    OUT.setdefault("D", {})[lab] = dict(break_even_uops_per_cycle=be_hi, bar_uops_per_cycle=hi)
# today's separate rates in uops/cycle for comparison
print(f"  today: Huffman batch {74/29:.2f} uops/cycle; shipped MTF front about "
      f"{M['ins']*31/25/(M['cyc']-M['miss']*MISS_CYC):.2f} (25 insns/31 uops hot path); front-ranks "
      f"{FR_INS*RHO['central']/(FR_MS*GHZ*1e6-FR_MISS*MISS_CYC):.2f} (derived)")
# held-out: per byte the joint front is 1.41-1.44x; trip statistics on dev
dv = OUT["B"]["dev"]
print(f"  held-out (dev captures): lits/batch {dv['lits_per_batch']:.2f} (x1 {lp['lits_per_batch']:.2f}), exit "
      f"mispredicts local-16 {dv['miss_local16']:.2f}/batch, fixed-F fused share {dv['fused_lo']:.3f}/{dv['fused_hi']:.3f}; "
      f"thresholds in uops/cycle are scale-free, so the held-out verdict equals x1's")
OUT["D"].update(ceiling_shipped_like=ceil_mtf, decomposition=[inv0, d1, d2, d3], ceiling=ceil_c, ceiling_lo=ceil_lo, ceiling_hi=ceil_hi + tails_ms, realistic=real, stated_central=v_var)
(HERE / "out").mkdir(exist_ok=True)
(HERE / "out/fj1_check.json").write_text(json.dumps(OUT, indent=1, default=float))
print("\nwrote out/fj1_check.json")
