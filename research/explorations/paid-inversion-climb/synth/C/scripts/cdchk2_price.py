#!/usr/bin/env python3
"""cdchk2_price.py (paid-inversion-climb): independent adversarial check of CD2 `claim-dead-all`
(synth/C/feed-feed-scratch-residency.md section 3). Own code throughout; it imports nothing from the inventor's
scr_attr.py / scr_claim.py and reads their outputs only to compare.

Build-free. Python 3 + numpy on:
  * research/cost-map/results/block-costs.tsv (233 Open x1 blocks);
  * the 16 shared captures (captures/load.py) for an own replay of the shipped ThinQ push (open/outq.rs:173-320
    at pin 10ffe9de12b6: Queues = QueuesOf<1008, 1024>, HAS_GUARD, init fill OVF_BIT | C, 2,048 B chunks);
  * ONE immutable evidence bundle, read with `git show` (no fetch, no ref change), sha256-checked:
        origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz   6239a09c...50fed8
    (the W = 1/4/10 fresh/populated first-touch micro and the in-situ 0.5.35 call on the i9-10900K);
  * recorded prices named inline (vocab/prices.md; synth/INV1/output-memory--1--check.md s2, s4;
    synth/INV1/wiring.md s1; synth/C/w-feed-w-composition.md C.3; research/explorations/contended-first-touch/
    readback/extras.txt).
Nothing is timed. Every number printed is PRICED, MEASURED (bundle) or labelled UNKNOWN.

    python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/cdchk2_price.py
"""
import csv
import hashlib
import io
import json
import statistics
import subprocess
import sys
import tarfile
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
ROOT = INV.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

GHZ = 4.9
LINE = 64
X1 = 233
BLOCKS_X4, OUT_X4 = 932, 838_800_784
BPB_PER_KB = 1e3 * BLOCKS_X4 / OUT_X4            # B/B per KB a block
LINES_PER_BPB = OUT_X4 / 4 / LINE                # x1 DRAM lines in 1 B/B (3,276,565)
BLOB = "origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz"
SHA = "6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8"
CEIL_GBS = 33.9
E2 = lambda bpb: bpb * OUT_X4 / CEIL_GBS / 1e6    # noqa: E731  wall floor, ms

# ---- recorded prices (sources in the docstring) --------------------------------------------------------------
CPI = dict(mtf=1.469, pass1=3.288, induction=2.542, wiring=7.032, chase=4.797)   # CPI-type route excess, ms x1
WIRING_BACKEND = 7.63            # wiring backend excess, direct - stream, at equal instructions a row (wiring.md s1)
INV_POOL = dict(wiring=7.63, chase=4.80, induction=2.54, pass1=3.29, mtf=1.47, huffman=0.0)  # inventor's pool
INV_ATTR = dict(wiring=1.0, chase=0.2, induction=0.3, pass1=0.5, mtf=0.3, huffman=0.0)
INV_RESID = dict(wiring=1.0 / 7.49, chase=0.2, induction=0.2, pass1=0.3, mtf=0.2, huffman=0.0)
L194_CYC = dict(low=2.7, central=6.1, top=13.4)  # cycles a removed DRAM line in situ (OM1 check s4)
D3666_CYC = 3.0                                  # distillate #3666, ~3 cycles a removed (spilled) line
F_MISS_REPLAY = 16_400 / 22_106                  # #3936 ten-worker replay: dead lines fetched / stored-first lines
S_RZ = 186 / 233                                 # blocks whose page tape record() already re-zeroes (L278, VM count)
CLAIM_NS = dict(floor=2 / GHZ, warm=LINE / 45.0, user1t=LINE * 0.045, lfb=24.55 / 12)
#   ns a line: L1 store port; L280 warm 45 GB/s; pass1_out_zero_byte 0.045 ns/B (the one measured user-mode
#   zero-fill price of a re-zeroed buffer, 1T); 12 line-fill buffers held for one 10T L3 round trip (rand_hop_l3_2m)
CALL_NS = 35 / GHZ
L3_OVER_DRAM = 24.55 / 87.83                     # rand_hop_l3_2m / rand_hop_dram_64m at 10T (prices.md)
FAULTS_X1 = 218_452 / 4                          # in-situ faults a call / 4 (x1)
SLOPE = (65.0, 157.7)                            # kernel cycles a fault per GB/s (composition C.3)
GBS_PER_BPB = OUT_X4 / 0.1359 / 1e9              # 1 B/B at the 135.9 ms call = this many GB/s


def lines_up(nbytes):
    return -(-int(nbytes) // LINE)


# ======================================================================== 1. region counts (own formulas)
def prod_blocks():
    rows = [r for r in csv.DictReader(open(ROOT / "research/cost-map/results/block-costs.tsv"), delimiter="\t")
            if r["is_open"] == "1"]
    assert len(rows) == X1
    keys = ("m", "strips", "init_nodes", "final_nodes", "num_pages", "put_bytes", "huff_syms", "mtf_runs")
    return [{k: int(r[k]) for k in keys} for r in rows]


def regions(g, ranks):
    """dead (stored-first) lines a block per claimable region: touched, claimed, calls, per-unit triggers"""
    m, ns, init = g["m"], g["strips"], g["init_nodes"]
    assert g["final_nodes"] <= init        # the arena never grows past its build, so [hot, 4m) is first stored at W
    hot = (20 if ranks else 16) * ns + 16 * (init + 1)
    w_in = max(0, (4 * m) // LINE - lines_up(hot))          # full lines inside [hot, 4m) (claim rounds inward)
    p = g["num_pages"]
    x_touch = 8 * p - 336 if p > 96 else 4 * p                # inventor's tape count (not re-derived here)
    x_claim = 8 * p + 28
    wt = 256 + g["put_bytes"]
    e_touch = lines_up(16 * (init + 1)) + lines_up(wt)
    h_touch = lines_up(g["huff_syms"])
    m_touch = lines_up(2 * g["mtf_runs"] + g["huff_syms"] // 4)
    r = dict(W=dict(st="wiring", touch=w_in, claim=w_in, calls=-(-w_in // 1024) or 1, units=0, share=1.0),
             X=dict(st="chase", touch=x_touch, claim=x_claim, calls=-(-p // 8), units=p, share=1 - S_RZ),
             E=dict(st="induction", touch=e_touch, claim=e_touch + 32, calls=1 + -(-wt // 4096), units=init,
                    share=1.0),
             H=dict(st="huffman", touch=h_touch, claim=h_touch + 32, calls=-(-g["huff_syms"] // 4096), units=0,
                    share=1.0))
    if not ranks:
        r["M"] = dict(st="mtf", touch=m_touch, claim=m_touch + 32, calls=-(-m_touch // 64), units=0, share=1.0)
    return r


# ======================================================================== 2. own ThinQ replay (region T)
def thinq_replay(B):
    """Shipped QueuesOf<1008, 1024>::push with HAS_GUARD (outq.rs:173-200, 243-320): returns per chunk
    (touched lines, taken while its byte already had a chunk)."""
    C, EP, OVF = 1008, 1 << 16, 1 << 31
    L = np.asarray(B.L)
    thin = np.asarray(B.thin).astype(np.int32)
    key = L.astype(np.int32) * 2 + thin
    cut = np.flatnonzero(np.diff(key)) + 1
    st = np.concatenate(([0], cut))
    en = np.concatenate((cut, [len(L)]))
    keep = thin[st] == 1
    st, en = st[keep].tolist(), en[keep].tolist()
    fill = [OVF | C] * 256
    tail = [-1] * 256
    has = [False] * 256
    ext, again = [], []
    rank = 0
    for s, e in zip(st, en):
        a = int(L[s])
        w = e - s
        f = fill[a]
        if w <= 16 and f + w <= C and (rank & (EP - 1)) + w < EP:      # fast path: 32 B at 2 f
            ext[tail[a]] = max(ext[tail[a]], 2 * f + 32)
            fill[a] = f + w
        else:                                                         # push_slow, rank by rank (4 at a time)
            left, mm = w, rank
            while left:
                if (fill[a] & (OVF - 1)) == C:                        # take_chunk
                    again.append(has[a])
                    has[a] = True
                    tail[a] = len(ext)
                    ext.append(0)
                    fill[a] = 0
                f = fill[a] & (OVF - 1)
                take = min(left, C - f, EP - (mm & (EP - 1)), 4)
                ext[tail[a]] = max(ext[tail[a]], 2 * (f + take))
                fill[a] += take
                mm += take
                left -= take
        rank += w
    assert rank == int(thin.sum())
    return [lines_up(x) for x in ext], again, rank


def thinq_all():
    out = dict(x1=dict(touched=0, covered=0, claimed=0, m=0, chunks=0), dev=dict(touched=0, covered=0, claimed=0,
                                                                               m=0, chunks=0))
    for b in blocks():
        tl, ag, m = thinq_replay(load(b))
        d = out[b[0]]
        d["touched"] += sum(tl)
        d["covered"] += sum(t for t, a in zip(tl, ag) if a)
        d["claimed"] += 32 * sum(ag)
        d["m"] += m
        d["chunks"] += len(tl)
    tot = {k: out["x1"][k] + out["dev"][k] for k in out["x1"]}
    for d in (out["x1"], out["dev"], tot):
        d["cover"] = d["covered"] / d["touched"]
        d["over"] = (d["claimed"] - d["covered"]) / d["touched"]
        d["lines_per_row"] = d["touched"] / d["m"]
    out["all"] = tot
    return out


# ======================================================================== 3. the measured analog (bundle)
def bundle():
    raw = subprocess.run(["git", "-C", str(ROOT), "show", BLOB], capture_output=True, check=True).stdout
    got = hashlib.sha256(raw).hexdigest()
    assert got == SHA, got
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        txt = tf.extractfile("run-20261223T164557Z/counts.jsonl").read().decode()
    rows = [json.loads(x) for x in txt.splitlines() if x.strip()]
    agg, pages = {}, {}
    for r in rows:
        if r.get("phase") not in ("count", "imc"):
            continue
        c, res = r["cell"], r["result"]
        pages[c] = res["map_pages"] if res.get("mode") == "micro" else res["len"] / 4096
        for k, v in r["counts"].items():
            agg.setdefault(c, {}).setdefault(k, []).append(v)
    per = {}
    for c, d in agg.items():
        p = pages[c]
        e = {k: statistics.median(v) / p for k, v in d.items()}
        e["rd_kib"] = statistics.median(d["uncore_imc/data_reads/"]) * 1024 / p
        e["wr_kib"] = statistics.median(d["uncore_imc/data_writes/"]) * 1024 / p
        per[c] = e
    return per


# ======================================================================== 4/5. pricing
def price(regs_all, sel, *, c_line, c_unit, pool, attr, resid, f_miss, f_nr, tq, frame="cpi", cyc=None,
          w_resid=None, t_pool=True):
    """charged CPU (ms x1) and traffic of claiming `sel`. frame 'cpi': stage CPI excess x attribution x (1-resid),
    as the inventor. frame 'line' (sequential regions only): DRAM lines removed x an in-situ price `cyc` a line;
    W always stays in the CPI frame (its backend excess is a direct counter attribution)."""
    nb = len(regs_all)
    cost = rd = wb = 0.0
    stall = {}
    lines_removed = 0.0
    for regs in regs_all:
        for k in sel:
            if k == "T" or k not in regs:
                continue
            r = regs[k]
            sh = r["share"]
            cost += (sh * r["claim"] * c_line + sh * r["calls"] * CALL_NS + c_unit * r["units"]) * 1e-6
            rem = sh * r["touch"] * f_miss * f_nr
            rd += rem * LINE / 1e3
            wb += sh * (r["claim"] - r["touch"]) * LINE / 1e3
            if k != "W":
                lines_removed += rem
    if "T" in sel and tq is not None:
        tl = tq["lines_per_row"] * 26_567_581 / X1               # touched queue lines a x1 block
        cl = tl * (tq["cover"] + tq["over"])
        cost += nb * cl * c_line * 1e-6
        rem = tl * tq["cover"] * f_miss * f_nr
        rd += nb * rem * LINE / 1e3
        wb += nb * tl * tq["over"] * LINE / 1e3
        lines_removed += nb * rem
    for k in sel:
        st = {"W": "wiring", "X": "chase", "E": "induction", "H": "huffman", "M": "mtf", "T": "pass1"}[k]
        if k != "W" and frame == "line":
            continue
        a = attr[st]
        rs = w_resid if (k == "W" and w_resid is not None) else resid[st]
        v = pool.get(st, 0.0) * a * (1 - rs)
        if k == "T":
            v = v * tq["cover"] if t_pool else 0.0
        stall[k] = v
    if frame == "line":
        stall["seq"] = lines_removed * cyc / GHZ * 1e-6
    s = sum(stall.values())
    net_kb = (rd - wb) / nb
    return dict(net=s - cost, stall=s, cost=cost, rd_kb=rd / nb, wb_kb=wb / nb, dbpb=-net_kb * BPB_PER_KB,
                items={k: round(v, 2) for k, v in stall.items()})


def main():
    P = prod_blocks()
    print("== 1. region counts (own formulas, 233 Open x1 blocks; means a block)")
    for arm, ranks in (("master", False), ("pr3940", True)):
        R = [regions(g, ranks) for g in P]
        row = []
        for k in "WXEHM":
            if k in R[0]:
                row.append(f"{k} touch {np.mean([r[k]['touch'] for r in R]):.0f} claim "
                           f"{np.mean([r[k]['claim'] * r[k]['share'] for r in R]):.0f}")
        print(f"  [{arm}] " + "; ".join(row))
    inv = json.load(open(HERE / "out/scr_claim.json"))

    print("\n== 2. own ThinQ replay (16 captures), chunk-at-take rule 'the byte already had a chunk'")
    tq = thinq_all()
    for k in ("x1", "dev", "all"):
        d = tq[k]
        print(f"  {k:3s}: chunks {d['chunks']}, touched lines {d['touched']}, cover {d['cover']:.4f}, over-claim "
              f"{d['over']:.4f}, touched lines a retained row {d['lines_per_row']:.5f}")
    print(f"  inventor: cover {inv['thinq_rule']['covered_share']:.4f}, over-claim "
          f"{inv['thinq_rule']['overclaim_share']:.4f} (all 16)")
    TQ = tq["all"]
    TQx1 = tq["x1"]

    print("\n== 3. the only measured fast-string claim on this i9 (kernel clear_page on fresh pages; bundle "
          "sha256 ok)")
    B = bundle()
    for w in (1, 4, 10):
        for mp in ("shared", "separate"):
            for pace in ("p0", "p4500"):
                f, p = B[f"micro-w{w}-{mp}-fresh-{pace}"], B[f"micro-w{w}-{mp}-populated-{pace}"]
                if pace == "p4500" and "l2rq_rfo_miss" not in f:
                    print(f"  W={w:2d} {mp:8s} {pace:5s}: reads fresh {f['rd_kib']:.2f} / populated {p['rd_kib']:.2f} "
                          f"KiB a page -> avoided share {(p['rd_kib'] - f['rd_kib']) / p['rd_kib']:.3f}")
                    continue
                print(f"  W={w:2d} {mp:8s} {pace:5s}: reads fresh {f['rd_kib']:.2f} / populated {p['rd_kib']:.2f} KiB "
                      f"a page -> avoided share {(p['rd_kib'] - f['rd_kib']) / p['rd_kib']:.3f}; L2 RFO misses a page "
                      f"fresh {f['l2rq_rfo_miss']:.1f} / populated {p['l2rq_rfo_miss']:.1f}; IMC read lines a page "
                      f"fresh {f['rd_kib'] * 16:.1f}")
    fnr10 = (B["micro-w10-shared-populated-p0"]["rd_kib"] - B["micro-w10-shared-fresh-p0"]["rd_kib"]) \
        / B["micro-w10-shared-populated-p0"]["rd_kib"]
    ins = B["insitu-10"]
    print(f"  in situ (insitu-10): reads {ins['rd_kib'] * 1024 / 4096:.3f} B/B, writes {ins['wr_kib'] * 1024 / 4096:.3f}"
          f" B/B; demand RFO offcore {ins['offcore_rfo']:.1f} a 4 KiB output page (fresh micro W10 "
          f"{B['micro-w10-shared-fresh-p0']['offcore_rfo']:.1f}): scratch demand RFOs ~"
          f"{(ins['offcore_rfo'] - B['micro-w10-shared-fresh-p0']['offcore_rfo']) * 204785 / 932:.0f} a block")
    print(f"  measured analog of f_noRFO at W=10: {fnr10:.3f} (the inventor's realistic; its ceiling uses 1.0)")

    # ---------------------------------------------------------------- 4. reproduction with the inventor's inputs
    print("\n== 4. reproduction of the inventor's CD2 rows (inventor inputs, own arithmetic)")
    tq_inv = dict(lines_per_row=inv["thinq_rule"]["touched"] / inv["thinq_rule"]["m"],
                  cover=inv["thinq_rule"]["covered_share"], over=inv["thinq_rule"]["overclaim_share"])

    def inv_regs(ranks):
        out = []
        for g in P:
            r = regions(g, ranks)
            m, ns, init = g["m"], g["strips"], g["init_nodes"]
            hot = (20 if ranks else 16) * ns + 16 * (init + 1)
            t = lines_up(max(0, 4 * m - hot))          # the inventor rounds the tail up, not inward
            r["W"].update(touch=t, claim=t, calls=1)
            out.append(r)
        return out
    ceil_kw = dict(c_line=CLAIM_NS["floor"], c_unit=0.0, pool=INV_POOL, attr={k: 1.0 for k in INV_ATTR},
                   resid={k: 0.0 for k in INV_RESID}, f_miss=1.0, f_nr=1.0)
    real_kw = dict(c_line=CLAIM_NS["warm"] * 1.3, c_unit=0.3, pool=INV_POOL, attr=INV_ATTR, resid=INV_RESID,
                   f_miss=F_MISS_REPLAY, f_nr=(4.01 - 1.05) / 4.01)
    # the inventor's X stall is credited on all blocks: emulate by a pool not scaled by the claimable share
    for arm, ranks, sel, key in (("master", False, "WXEHTM", "WXEHTM"), ("pr3940", True, "WXEHT", "WXEHT")):
        Ri = inv_regs(ranks)
        c = price(Ri, sel, tq=tq_inv, **ceil_kw)
        r = price(Ri, sel, tq=tq_inv, **real_kw)
        ic, ir = inv["arms"][arm][key]["ceil"], inv["arms"][arm][key]["real"]
        print(f"  [{arm} {sel}] ceiling {c['net']:.2f} (inventor {ic['net_ms_x1']}), dB/B {c['dbpb']:+.3f} "
              f"({ic['dBpB']:+.3f}); realistic {r['net']:.2f} ({ir['net_ms_x1']}), dB/B {r['dbpb']:+.3f} "
              f"({ir['dBpB']:+.3f}); claim cost real {r['cost']:.2f} ({ir['cost_ms_x1']})")

    # ---------------------------------------------------------------- 5. corrected rows
    print("\n== 5. corrected CD2 (own counts, own ThinQ replay; each row adds one correction to the one above)")
    Rm = [regions(g, False) for g in P]
    R40 = [regions(g, True) for g in P]
    pool_x = dict(INV_POOL)
    rows = []

    def show(tag, res):
        rows.append((tag, res))
        print(f"  {tag:78s} net {res['net']:6.2f}  (stall {res['stall']:5.2f} - claim {res['cost']:5.2f}); reads "
              f"-{res['rd_kb']:.0f} KB, wb +{res['wb_kb']:.0f} KB a block; dB/B {res['dbpb']:+.3f}  {res['items']}")
        return res
    kw = dict(ceil_kw)
    show("C0 ceiling, own counts and replay, inventor inputs", price(Rm, "WXEHTM", tq=TQ, **kw))
    pool_x["chase"] = INV_POOL["chase"] * (1 - S_RZ)
    kw["pool"] = pool_x
    show("C1 + chase excess only on the claimable 47/233 blocks", price(Rm, "WXEHTM", tq=TQ, **kw))
    pool_c = dict(pool_x, wiring=CPI["wiring"], chase=CPI["chase"] * (1 - S_RZ), induction=CPI["induction"],
                  pass1=CPI["pass1"], mtf=CPI["mtf"])
    kw["pool"] = pool_c
    show("C2 + CPI-type credit base (19.13; wiring 7.03)", price(Rm, "WXEHTM", tq=TQ, **kw))
    kw["f_nr"] = fnr10
    c3 = show("C3 + traffic at the measured no-read share 0.738 (CPU unchanged)", price(Rm, "WXEHTM", tq=TQ, **kw))
    c4 = show("C4 + sequential regions priced per removed line, L194 top 13.4 cycles",
              price(Rm, "WXEHTM", tq=TQ, frame="line", cyc=L194_CYC["top"], **kw))
    c4b = show("C4' as C4 at f_nr 1.0 (the theoretical bound)",
               price(Rm, "WXEHTM", tq=TQ, frame="line", cyc=L194_CYC["top"], **dict(kw, f_nr=1.0)))
    print("  [#3940 head: M absent; pass1 is gone under #3940, so T keeps its claim but loses its credit]")
    c40 = show("C2' #3940 WXEHT, CPI base, X corrected, T credit void",
               price(R40, "WXEHT", tq=TQ, t_pool=False, **dict(kw, f_nr=1.0)))
    show("C2'' #3940 WXEH (T not claimed: it waits for the holder)", price(R40, "WXEH", tq=TQ, **dict(kw, f_nr=1.0)))

    print("\n  realistic")
    rk = dict(c_line=CLAIM_NS["warm"] * 1.3, c_unit=0.3, pool=pool_c, attr=INV_ATTR, resid=INV_RESID,
              f_miss=F_MISS_REPLAY, f_nr=fnr10)
    show("R0 inventor attribution, CPI base, X on claimable blocks, claim 1.85 ns", price(Rm, "WXEHTM", tq=TQ, **rk))
    r1 = show("R1 sequential regions per removed line, L194 central 6.1 cycles",
              price(Rm, "WXEHTM", tq=TQ, frame="line", cyc=L194_CYC["central"], **rk))
    rk2 = dict(rk, pool=dict(pool_c, wiring=WIRING_BACKEND))
    r2 = show("R2 + W at its backend 7.63 with an L3-hit residual 0.28 (10T latency ratio)",
              price(Rm, "WXEHTM", tq=TQ, frame="line", cyc=L194_CYC["central"], w_resid=L3_OVER_DRAM, **rk2))
    r3 = show("R3 + cold claim at the measured 1T user-mode zero-fill price 2.88 ns a line",
              price(Rm, "WXEHTM", tq=TQ, frame="line", cyc=L194_CYC["central"], w_resid=L3_OVER_DRAM,
                    **dict(rk2, c_line=CLAIM_NS["user1t"])))
    show("R3' as R3 at the fill-buffer bound 12 x 64 B / 24.55 ns = 2.05 ns a line",
         price(Rm, "WXEHTM", tq=TQ, frame="line", cyc=L194_CYC["central"], w_resid=L3_OVER_DRAM,
               **dict(rk2, c_line=CLAIM_NS["lfb"])))
    show("R3 low (L194 2.7 cycles)", price(Rm, "WXEHTM", tq=TQ, frame="line", cyc=L194_CYC["low"],
                                          w_resid=L3_OVER_DRAM, **dict(rk2, c_line=CLAIM_NS["user1t"])))
    show("R3 high (L194 13.4 cycles, inventor's warm claim 1.85 ns)",
         price(Rm, "WXEHTM", tq=TQ, frame="line", cyc=L194_CYC["top"], w_resid=L3_OVER_DRAM, **rk2))
    show("R3 #3940 WXEH", price(R40, "WXEH", tq=TQ, frame="line", cyc=L194_CYC["central"], w_resid=L3_OVER_DRAM,
                                **dict(rk2, c_line=CLAIM_NS["user1t"])))
    inc = {}
    for k in "XEHMT":
        inc[k] = price(Rm, k, tq=TQ, frame="line", cyc=L194_CYC["central"],
                       **dict(rk2, c_line=CLAIM_NS["warm"] * 1.3))
    print("  per-region increments over CD1-W, realistic, inventor's warm claim price 1.85 ns, L194 central: "
          + ", ".join(f"{k} {v['net']:+.2f} ms / {v['dbpb']:+.3f} B/B" for k, v in inc.items()))

    print("\n== 6. per-line break-even of a sequential claim (volume-free, so x1 and held-out alike)")
    for name, cyc in (("#3666", D3666_CYC), ("L194 low", 2.7), ("L194 central", 6.1), ("L194 top", 13.4)):
        v = cyc / GHZ
        print(f"  {name:13s} {cyc:4.1f} cycles = {v:.3f} ns a removed line; break-even claim price at f_miss x f_nr "
              f"{F_MISS_REPLAY * fnr10:.3f}: {v * F_MISS_REPLAY * fnr10:.3f} ns, at 1 x 0.738: {v * fnr10:.3f} ns, "
              f"at 1 x 1: {v:.3f} ns")
    print(f"  claim prices: floor {CLAIM_NS['floor']:.3f}, L280 warm {CLAIM_NS['warm']:.3f} (x1.3 = "
          f"{CLAIM_NS['warm'] * 1.3:.3f}), 1T user zero-fill {CLAIM_NS['user1t']:.3f} ns a line")

    print("\n== 7. traffic, E2 and reopen condition (b)")
    allc, allr = c3, rows[[t for t, _ in rows].index("R0 inventor attribution, CPI base, X on claimable blocks, "
                                                      "claim 1.85 ns")][1]
    full = price(Rm, "WXEHTM", tq=TQ, **dict(kw, f_nr=1.0))
    need_kb = 0.73 / BPB_PER_KB
    f_need = (need_kb + full["wb_kb"]) / full["rd_kb"]
    print(f"  reads removable at f_miss = f_nr = 1: {full['rd_kb']:.0f} KB a block, over-claim +{full['wb_kb']:.0f} KB; "
          f"0.73 B/B = {need_kb:.0f} KB a block net -> needs f_miss x f_nr >= {f_need:.3f} (replay x measured analog "
          f"= {F_MISS_REPLAY * fnr10:.3f}; at f_nr 0.738 needs f_miss >= {f_need / fnr10:.3f})")
    for tag, d in (("inventor ceiling (f = 1 x 1)", full["dbpb"]), ("ceiling at measured f_nr (f = 1 x .738)",
                                                                   allc["dbpb"]),
                   ("realistic (f = .742 x .738)", allr["dbpb"])):
        b = 4.121 + d
        print(f"  {tag:42s}: dB/B {d:+.3f} -> {b:.3f} B/B, E2 floor {E2(b):.1f} ms (10 GB/s = 83.9)")
        for oname, keep in (("#3936 O1-O4 (38-56% of dead fetches)", (0.62, 0.44)),
                            ("OM1 (removes 0.27-0.49 of induced)", (0.73, 0.51))):
            print(f"      CD2 increment on top of {oname}: {d * keep[0]:+.3f} to {d * keep[1]:+.3f} B/B")
    for tag, d in (("ceiling .738", allc["dbpb"]), ("realistic", allr["dbpb"])):
        lo, hi = (-d * s * GBS_PER_BPB * FAULTS_X1 / GHZ * 1e-6 for s in SLOPE)
        print(f"  fault-coupling credit ({tag}, UNKNOWN transfer, not credited): {lo:.1f}-{hi:.1f} ms x1 "
              f"(4.47-10.85 ms x1 a B/B)")

    print("\n== 8. implied in-situ price of the inventor's CPU credit (cycles a removed DRAM line)")
    for tag, st, kb in (("ceiling, all regions", 18.811, 1035.8), ("realistic, all regions", 9.172, 567.2),
                        ("ceiling, sequential E+H+M+T+X", 18.811 - 7.63, 1035.8 - 4382 * 64 / 1e3)):
        ln = kb * 1e3 / LINE * X1
        print(f"  {tag:32s}: {st:.2f} ms x1 over {ln / 1e6:.3f} M lines x1 = {st * 1e6 * GHZ / ln:.1f} cycles a line "
              f"(L194 2.7 / 6.1 / 13.4; #3666 ~3)")
    w_lines = np.mean([r["W"]["touch"] for r in Rm]) * X1
    print(f"  W alone: 7.63 ms over {w_lines / 1e6:.3f} M tail lines = {7.63e6 * GHZ / w_lines:.1f} cycles a line "
          f"(random stores; a direct backend attribution, not the L194 mix)")


if __name__ == "__main__":
    main()
