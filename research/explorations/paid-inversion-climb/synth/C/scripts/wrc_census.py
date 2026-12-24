#!/usr/bin/env python3
"""wrc_census.py (climb b, seed-sys-wire-run-contract): build-free census of literal contraction fused
into wiring, on the 16 shared captures.

Decoder (Open) convention, as in bands_census.reference_rows: the word of thin row x is the text after
L[x] through L[q] (q = next thin row); its last byte a = L[q] is the band byte; its first byte is F(x).
A literal row has a one-byte word (q = psi(x)). Bands are the exact production bands (bands_census.shipped,
16/16 exact). The contraction is the strict alphabet-DAG rule run as one descending-rank sweep over the
wiring's byte buckets: source d (band byte a) takes its target t when

    rank(a) < rank(F(t))  and  t is a literal row  and  depth(t) < K  and  t != mark
    and the band is not an RLE1 band (suffix band: w[-2] == a; AA band: a target in J(a,1))
    and len(w) + 1 + depth(t) <= 16 (merged word stays an inline code)

Then links[d] = (w ++ word(t), next(t)) and depth(d) = 1 + depth(t). The pulled row's own link stays
written (it was written in its own, earlier, bucket). The contracted tour is chased from the mark and
compared byte for byte with the block text (exactness on the captures).

    python3 wrc_census.py                 # 16 blocks, K = 1, 2, 3; one line a block and K, then totals
    python3 wrc_census.py --noexcl        # the same without the RLE1 band exclusions (loss measurement)
    python3 wrc_census.py --refined       # the body's rule: only quartet-ending suffix bands excluded
    python3 wrc_census.py --refined --litsrc   # literal sources only (literal pairs; the L249-shaped variant)
Writes out/wrc_census.json and prints the totals.
"""
import json
import sys
from collections import OrderedDict
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
REPO = INV.parents[2]
sys.path.insert(0, str(INV / "captures"))
sys.path.insert(0, str(HERE))
from load import blocks, load  # noqa: E402
from bands_census import shipped  # noqa: E402

ORDER = REPO / "research/permutation-product-probes/alphabet-dag-literal-contraction/order-frozen.tsv"


def rank_table():
    rk = np.zeros(256, np.int64)
    for line in ORDER.read_text().splitlines():
        if line.startswith("#"):
            continue
        r, b_all, _b_lit = (int(x) for x in line.split("\t"))
        rk[b_all] = r
    assert sorted(rk.tolist()) == list(range(256))
    return rk


def decoder_rows(B):
    """Per S-rank d: target d, decoder word (bytes), first byte F; the k order; the mark."""
    n = B.n
    psi = np.asarray(B.psi, dtype=np.int64)
    LF = np.empty(n, np.int64)
    LF[psi] = np.arange(n)
    thin = np.asarray(B.thin)
    drank = np.cumsum(thin) - 1
    S = np.asarray(B.S, dtype=np.int64)
    off = np.asarray(B.off, dtype=np.int64)
    wlen = np.asarray(B.wlen, dtype=np.int64)
    text = np.asarray(B.text)
    m = len(S)
    q = np.roll(S, -1)
    korder = np.argsort(LF[q], kind="stable")
    tt = np.concatenate([text, text])
    dsrc = drank[S]
    dtgt = drank[q]
    words_t = [tt[o + 1:o + w + 1].tobytes() for o, w in zip(off.tolist(), wlen.tolist())]
    word = [b""] * m
    tgt = np.empty(m, np.int64)
    for t in range(m):
        d = int(dsrc[t])
        word[d] = words_t[t]
        tgt[d] = dtgt[t]
    F = np.frombuffer(bytes(w[0] for w in word), dtype=np.uint8).astype(np.int64)
    assert (np.diff(F) >= 0).all(), "F must be nondecreasing in d"
    mark = int(drank[B.p])
    assert int(off[np.flatnonzero(S == B.p)[0]]) == n - 1
    return dict(m=m, n=n, tgt=tgt, word=word, F=F, korder=korder, dsrc=dsrc, dtgt=dtgt, mark=mark,
                text=text.tobytes())


def contract(R, bands, rk, K, excl=True, inline_cap=16, src="all"):
    """One descending-rank sweep. Returns per-d current word/next, dead mask and counters.
    src="lit" restricts sources to literal bands (literal pairs "ac" only; the L249-shaped variant)."""
    m, F, tgt, word, mark = R["m"], R["F"], R["tgt"], R["word"], R["mark"]
    lit = np.fromiter((len(w) == 1 for w in word), dtype=bool, count=m)
    lo1 = np.searchsorted(F, np.arange(256), "left")
    hi1 = np.searchsorted(F, np.arange(256), "right")
    cur_w = list(word)
    cur_n = tgt.copy()
    depth = np.zeros(m, np.int64)
    dead = np.zeros(m, bool)
    # bands grouped by byte (seal order is byte-ascending, k-ascending)
    byband = [[] for _ in range(256)]
    k0 = 0
    for bi, (kend, dst, wd) in enumerate(bands):
        byband[wd[-1]].append((bi, k0, kend, dst, bytes(wd)))
        k0 = kend
    c = dict(bands=len(bands), excl_suffix=0, excl_aa=0, excl_len=0, rows_excl=0, seg_total=0, seg_elig=0,
             rows_elig=0, rows_elig_bands=0, pulled=0, runs=0, mint_pairs=0, lines_pulled=0, bands_with_pull=0,
             pulled_by_depth=[0, 0, 0, 0], lost_len=0, rows_band_multi_seg=0, bands_multi_seg=0,
             bands_elig=0, lit_bands=0, g_l1=0, g_l2=0, g_miss=0, elig_lit_blocked=0)
    # LRU screen of the links lines wiring touches (band writes, then the pull gathers), UNKNOWN class:
    # capacities 512 lines (L1d) and 3,000 lines (about 3/4 of a 256 KiB L2; the queue and P compete)
    l1 = OrderedDict(); l2 = OrderedDict()

    def touch(ln, gather):
        h1 = ln in l1
        h2 = ln in l2
        for cache, cap in ((l1, 512), (l2, 3000)):
            if ln in cache:
                cache.move_to_end(ln)
            else:
                cache[ln] = None
                if len(cache) > cap:
                    cache.popitem(last=False)
        if gather:
            if h1:
                c["g_l1"] += 1
            elif h2:
                c["g_l2"] += 1
            else:
                c["g_miss"] += 1
    mint_words = set()
    mint_pairs = set()
    for a in sorted(range(256), key=lambda b: -rk[b]):
        ra = rk[a]
        for (bi, k0, kend, dst, wd) in byband[a]:
            span = kend - k0
            ts = tgt[dst:dst + span]
            if len(wd) == 1:
                c["lit_bands"] += 1
            for ln in range(dst >> 4, ((dst + span - 1) >> 4) + 1):
                touch(ln, False)
            # production order check: band rows d = dst..dst+span have increasing targets
            fs = F[ts]
            nseg = int((np.diff(fs) != 0).sum()) + 1 if span else 0
            c["seg_total"] += nseg
            if nseg > 1:
                c["bands_multi_seg"] += 1
                c["rows_band_multi_seg"] += span
            is_suffix = len(wd) >= 2 and wd[-2] == a
            is_aa = bool(((ts >= lo1[a]) & (ts < hi1[a])).any())
            if excl == "refined":
                # only a suffix band whose word ends with a full quartet (max_j = 4: every next byte is a
                # count byte) is excluded; AA and max_j 2-3 suffix records are cut to their J(a,1)-target
                # sub-range, whose targets (F = a) are ineligible anyway
                is_suffix = len(wd) >= 4 and wd[-4:] == bytes([a]) * 4
                is_aa = False
            if excl and (is_suffix or is_aa):
                c["excl_suffix"] += int(is_suffix)
                c["excl_aa"] += int(is_aa and not is_suffix)
                c["rows_excl"] += span
                continue
            if len(wd) + 1 > inline_cap:
                c["excl_len"] += 1
                c["rows_excl"] += span
                continue
            if src == "lit" and len(wd) != 1:
                continue
            elig = rk[fs] > ra
            ne = int(elig.sum())
            if ne == 0:
                continue
            c["seg_elig"] += len(set(fs[elig].tolist()))
            c["bands_elig"] += 1
            c["rows_elig"] += ne
            c["rows_elig_bands"] += span
            prev_pull = False
            any_pull = False
            lines = set()
            for i in range(span):
                d = dst + i
                t = int(ts[i])
                pull = False
                if elig[i] and lit[t] and depth[t] < K and t != mark and not dead[t]:
                    if len(wd) + len(cur_w[t]) <= inline_cap:
                        pull = True
                    else:
                        c["lost_len"] += 1
                elif elig[i] and lit[t]:
                    # the P bit is set (literal at seal) but t is merged (depth >= K) or the mark: the kernel
                    # gathers edges[t] for this lane and keeps the plain entry
                    c["elig_lit_blocked"] += 1
                if pull:
                    c["pulled"] += 1
                    c["pulled_by_depth"][int(depth[t])] += 1
                    if not prev_pull:
                        c["runs"] += 1
                    lines.add(t >> 4)
                    mw = wd + cur_w[t]
                    mint_words.add(mw)
                    mint_pairs.add((bi, cur_w[t]))
                    cur_w[d] = mw
                    cur_n[d] = cur_n[t]
                    depth[d] = 1 + depth[t]
                    dead[t] = True
                    any_pull = True
                prev_pull = pull
            c["lines_pulled"] += len(lines)
            for ln in sorted(lines):
                touch(ln, True)
            c["bands_with_pull"] += int(any_pull)
    c["mint_pairs"] = len(mint_pairs)
    c["mint_words"] = len(mint_words)
    return cur_w, cur_n, dead, c, mint_words


def chase_check(R, cur_w, cur_n, dead):
    m, n, mark = R["m"], R["n"], R["mark"]
    out = []
    x = mark
    hops = 0
    got = 0
    while True:
        assert not dead[x]
        out.append(cur_w[x])
        got += len(cur_w[x])
        x = int(cur_n[x])
        hops += 1
        if x == mark or hops > m:
            break
    s = b"".join(out)
    return s == R["text"], hops, int(m - dead.sum())


def codes_and_limits(R, bands, new_codes):
    m = R["m"]
    bits = (m - 1).bit_length()
    stop = min((2**32 - 1) >> bits, 65535)
    inline = sum(1 for (_k, _d, wd) in bands if 2 <= len(wd) <= 16)
    longs = len({bytes(wd) for (_k, _d, wd) in bands if len(wd) > 16})
    base = 256 + inline + longs
    return dict(bits=bits, stop=stop, base_codes=base, new_codes=new_codes, total_codes=base + new_codes,
                over=int(base + new_codes >= stop))


def spell_l1(R, cur_w, cur_n, dead, bands, mint_order, cap_lines=320):
    """Screen only (UNKNOWN class): LRU of dictionary lines (16-B slots, 4 a line; widths 64 a line) touched
    by the tour's code sequence, original against contracted. Returns misses per visit."""
    word, tgt, mark, m = R["word"], R["tgt"], R["mark"], R["m"]
    code_of = {}
    nxt = 256
    for (_k, _d, wd) in bands:
        b = bytes(wd)
        if len(b) == 1:
            continue
        if len(b) <= 16:
            code_of.setdefault(("band", _d), nxt)
            nxt += 1
        elif b not in code_of:
            code_of[b] = nxt
            nxt += 1

    def lru_run(seq):
        cache = OrderedDict()
        miss = 0
        for ln in seq:
            if ln in cache:
                cache.move_to_end(ln)
            else:
                miss += 1
                cache[ln] = None
                if len(cache) > cap_lines:
                    cache.popitem(last=False)
        return miss

    # band code per d (inline: band identity; long: dedup word)
    band_code = np.empty(m, np.int64)
    for (kend, dst, wd) in bands:
        pass
    k0 = 0
    for (kend, dst, wd) in bands:
        span = kend - k0
        b = bytes(wd)
        if len(b) == 1:
            cc = b[0]
        elif len(b) <= 16:
            cc = code_of[("band", dst)]
        else:
            cc = code_of[b]
        band_code[dst:dst + span] = cc
        k0 = kend
    mint_code = {w: nxt + i for i, w in enumerate(mint_order)}

    def seq_for(contracted):
        seq = []
        x = mark
        hops = 0
        while True:
            if contracted and cur_w[x] != word[x]:
                cc = mint_code[cur_w[x]]
            else:
                cc = int(band_code[x])
            seq.append(("s", cc >> 2))
            seq.append(("w", cc >> 6))
            x = int(cur_n[x]) if contracted else int(tgt[x])
            hops += 1
            if x == mark:
                break
        return seq, hops

    s0, h0 = seq_for(False)
    s1, h1 = seq_for(True)
    return dict(l1miss_orig=lru_run(s0), visits_orig=h0, l1miss_contr=lru_run(s1), visits_contr=h1,
                dict_codes_orig=nxt, dict_codes_contr=nxt + len(mint_order))


def main():
    excl = "full"
    if "--noexcl" in sys.argv:
        excl = None
    if "--refined" in sys.argv:
        excl = "refined"
    src = "lit" if "--litsrc" in sys.argv else "all"
    rk = rank_table()
    res = []
    for b in blocks():
        B = load(b)
        R = decoder_rows(B)
        sh = shipped(B)
        bands = sh["bands"]
        # bands reproduce the rows (k order) exactly
        k0 = 0
        for (kend, dst, wd) in bands:
            ks = R["korder"][k0:kend]
            assert (R["dsrc"][ks] == np.arange(dst, dst + kend - k0)).all()
            k0 = kend
        lit_frac = float(np.mean([len(w) == 1 for w in R["word"]]))
        for K in (1, 2, 3):
            cur_w, cur_n, dead, c, mw = contract(R, bands, rk, K, excl=excl, src=src)
            ok, hops, retained = chase_check(R, cur_w, cur_n, dead)
            lim = codes_and_limits(R, bands, c["mint_words"])
            lim_nd = codes_and_limits(R, bands, c["mint_pairs"])
            row = dict(tag=f"{b[0]}-b{b[1]}", K=K, n=R["n"], m=R["m"], lit=lit_frac, exact=ok, hops=hops,
                       retained=retained, **{k: v for k, v in c.items() if k != "pulled_by_depth"},
                       pulled_by_depth=c["pulled_by_depth"], codes=lim, codes_nodedup=lim_nd,
                       pbits_bytes=(R["m"] + 7) // 8)
            if K in (1, 3) and excl == "refined":
                row["spell"] = spell_l1(R, cur_w, cur_n, dead, bands, sorted(mw))
            res.append(row)
            print(json.dumps(row), flush=True)
    tag = {"full": "", None: "_noexcl", "refined": "_refined"}[excl] + ("_litsrc" if src == "lit" else "")
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out" / f"wrc_census{tag}.json").write_text(json.dumps(res, indent=0) + "\n")
    # totals
    for grp in ("x1", "dev"):
        for K in (1, 2, 3):
            rows = [r for r in res if r["tag"].startswith(grp) and r["K"] == K]
            tot = {k: sum(r[k] for r in rows) for k in ("m", "pulled", "rows_elig", "rows_elig_bands", "runs",
                                                        "mint_pairs", "mint_words", "lines_pulled", "bands",
                                                        "bands_with_pull", "rows_excl", "excl_suffix", "excl_aa",
                                                        "excl_len", "seg_total", "seg_elig", "lost_len",
                                                        "bands_multi_seg", "rows_band_multi_seg")}
            over = sum(r["codes"]["over"] for r in rows)
            ex = all(r["exact"] for r in rows)
            print(f"TOTAL {grp} K={K} exact={ex} m={tot['m']} pulled={tot['pulled']} "
                  f"frac={tot['pulled'] / tot['m']:.4f} rows_elig={tot['rows_elig'] / tot['m']:.4f} "
                  f"rows_elig_bands={tot['rows_elig_bands'] / tot['m']:.4f} runs/m={tot['runs'] / tot['m']:.4f} "
                  f"rows/run={tot['pulled'] / max(1, tot['runs']):.2f} lines/pulled={tot['lines_pulled'] / max(1, tot['pulled']):.3f} "
                  f"mint_pairs/band={tot['mint_pairs'] / tot['bands']:.3f} mint_words/band={tot['mint_words'] / tot['bands']:.3f} "
                  f"bands_with_pull/band={tot['bands_with_pull'] / tot['bands']:.3f} rows_excl/m={tot['rows_excl'] / tot['m']:.4f} "
                  f"excl s/aa/len={tot['excl_suffix']}/{tot['excl_aa']}/{tot['excl_len']} seg/band={tot['seg_total'] / tot['bands']:.3f} "
                  f"lost_len={tot['lost_len']} over_code_limit={over}", flush=True)


if __name__ == "__main__":
    main()
