#!/usr/bin/env python3
"""Independent adversarial check of candidate `heldout-leg-closer` (synth/C/w-feed-w-distinct.md, K2).

Candidate: #3940 (3e28f5db) with Cap'(m, r, n) = m <= 0.30 n && m <= 2 x records (the unit-price-drift second
bound) in try_front's end check (src/runs/ranks.rs:80-81), MAX_LITERALS moved with it, build-once for declines.

BUILD-FREE: Python 3 + numpy on the 16 shared captures and on recorded tables only; source constants are read
with `git show 3e28f5db:...` (read-only). Nothing is compiled, no corpus or capture is rebuilt.

Sections (printed, and written to scripts/out/heldout_leg_closer_check.json):
  A. counts the candidate cites, re-read from the recorded tables (census, stage-prices-and-arms, round 1)
  B. the front's admission inputs on the 16 captures: m, strips and records as try_front computes them
     (3e28f5db ranks.rs emit!/strip! rules), against the capture meta; literal symbols / records (the proxy
     that maps a recorded rec/n to MAX_LITERALS' literal share); queue-chunk capacity at 0.30 n (SPARE)
  C. the 21 refused distinct-1200 blocks (round 1, VM one worker, v0.5.35): which Cap' x MAX_LITERALS
     settings admit them, and the saving as a share of block time, of the call, and in x1-eq ms
  D. the newly-admitted table (unit-price-drift): Cap' on every tag, Wikidata saving, guard losers admitted
     (open/seg > 1), blocks that would newly pay a wasted front-ranks pass under a moved gate
  E. `runs` (the guard MAX_LITERALS was chosen on, ranks.rs:24): the bracket the records allow on its m/n
  F. whole-dump bound (difficult-block-fallback, L267: 0 of 9,849 full blocks over 0.27 n) and x1 effect of
     moving the gate (the 5 dense x1 blocks at r/n 0.151-0.206, src/open.rs:2281-2283 at 3e28f5db)

Usage:  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/heldout_leg_closer_check.py
Pins:   captures per captures/MANIFEST.json (load.py ROOT); #3940 head 3e28f5db; recorded tables as named.
"""
import json
import math
import pathlib
import re
import subprocess
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
INV = HERE.parents[2]
ROOT = HERE.parents[5]
sys.path.insert(0, str(INV / "captures"))
import load  # noqa: E402

SCR = ROOT / "research/composition-probes/shared-cache-residual/results"
UPD = ROOT / "research/composition-probes/unit-price-drift/results"
PIN = "3e28f5db"
MAX_LEN = 900_000
LIMIT = 16
REC_CAP = 127                     # 3e28f5db src/runs.rs:30
X1_CALL = 352.677                 # x1 CPU ms, whole call (task)
BAR = 10.58
I9_RATIO = (232.2 / 853_199_974) / (136.5 / (4 * 209_697_662))   # inventor's held-out call factor
HELDOUT_CALL_X1EQ = X1_CALL * I9_RATIO                           # ~590 ms x1-eq
PLAN_SHARE = 0.81                 # inventor's plan share of the call (kept to compare like with like)


def src(path):
    return subprocess.run(["git", "-C", str(ROOT), "show", f"{PIN}:{path}"], check=True,
                          capture_output=True, text=True).stdout


def const(text, name):
    m = re.search(rf"const {name}: [^=]+= ([^;]+);", text)
    return m.group(1).strip() if m else None


# ---------------------------------------------------------------- A. recorded counts
def section_a():
    out = {}
    cen = (SCR / "census.txt").read_text().splitlines()
    cur = None
    for ln in cen:
        h = re.match(r"(\S+) (\d+) blocks (\d+) bytes plan ms ([\d.]+)", ln)
        if h:
            cur = h.group(1)
            out[cur] = dict(blocks=int(h.group(2)), bytes=int(h.group(3)), plan_ms=float(h.group(4)), kinds={})
            continue
        k = re.match(r"\s+\('(\w+)', '(\w+)'\) blocks (\d+) bytes ([\d.]+)% plan ms ([\d.]+)", ln)
        if k and cur:
            out[cur]["kinds"][f"{k.group(1)}/{k.group(2)}"] = dict(
                blocks=int(k.group(3)), bytes_pct=float(k.group(4)), plan_ms=float(k.group(5)))
    arms = {}
    cur = None
    for ln in (UPD / "stage-prices-and-arms.txt").read_text().splitlines():
        h = re.match(r"(\S+\.tsv) big (\d+) refused (\d+) scanned\+admitted (\d+)", ln)
        if h:
            cur = h.group(1)
            arms[cur] = dict(big=int(h.group(2)), refused=int(h.group(3)), arms={})
            continue
        a = re.match(r"\s+arm (\d) total ([\d.]+) ratio ([\d.]+) \| refused ([\d.]+) .*wcap ([\d.]+)", ln)
        if a and cur:
            arms[cur]["arms"][int(a.group(1))] = dict(total=float(a.group(2)), ratio=float(a.group(3)),
                                                      refused_ms=float(a.group(4)), wcap=float(a.group(5)))
    return dict(census=out, arms=arms)


# ---------------------------------------------------------------- B. captures
def front_counts(L, p):
    """m, strips and records as 3e28f5db try_front/front compute them (ranks.rs emit!/strip!/queue!)."""
    n = L.size
    edges = np.flatnonzero(L[1:] != L[:-1]) + 1
    starts = np.concatenate(([0], edges)).astype(np.int64)
    lens = np.diff(np.concatenate((starts, [n]))).astype(np.int64)
    thin = lens <= LIMIT
    m = int(lens[thin].sum())
    strip_runs = int((~thin).sum())
    strip_records = int(np.ceil(lens[~thin] / REC_CAP).sum())
    strips = strip_runs
    # the strip run holding p: a strip before p (if any), p kept as a run of one, a strip after p (if any)
    i = int(np.searchsorted(starts, p, side="right") - 1)
    if not thin[i]:
        f, w = int(starts[i]), int(lens[i])
        strips += -1 + (1 if f < p else 0) + (1 if p + 1 < f + w else 0)
        m += 1
    r = int(lens.size)
    records = r - strip_runs + strip_records
    # per-byte thin counts, for the queue-chunk use: sum over bytes of ceil(thin_a / CHUNK)
    thin_by_byte = np.bincount(L[starts[thin]].astype(np.int64), weights=lens[thin], minlength=256)
    return dict(n=n, r=r, m=m, strips=strips, records=records, thin_by_byte=thin_by_byte)


def section_b(chunk, stride):
    rows = []
    for b in load.blocks():
        B = load.load(b)
        L = np.asarray(B.L)
        fc = front_counts(L, int(B.p))
        syms = np.asarray(B.syms).astype(np.int64)
        eob = int(syms[-1])
        lits = int(np.count_nonzero((syms > 1) & (syms != eob)))
        thin_meta = int(np.count_nonzero(np.asarray(B.thin)))
        used = int(np.ceil(fc["thin_by_byte"][fc["thin_by_byte"] > 0] / chunk).sum())
        in_out = (MAX_LEN + 16 + 256 * 2 * stride) // (2 * stride)
        rows.append(dict(tag=B.meta["tag"], idx=B.meta["idx"], n=fc["n"], r=fc["r"], lits=lits,
                         records=fc["records"], m_front=fc["m"], m_meta=int(B.meta["m"]), thin_meta=thin_meta,
                         strips_front=fc["strips"], strips_meta=int(B.meta["strips"]),
                         lit_share=lits / MAX_LEN, rec_n=fc["records"] / fc["n"], m_n=fc["m"] / fc["n"],
                         m_rec=fc["m"] / fc["records"], lits_over_records=lits / fc["records"],
                         chunks_used=used, chunks_in_out=in_out))
    return rows


# ---------------------------------------------------------------- C. round 1 refused blocks
def round1():
    blocks, cur = {}, None
    for ln in (SCR / "round1-refused.txt").read_text().splitlines():
        h = re.match(r"(\S+) total block ms ([\d.]+)", ln)
        if h:
            cur = h.group(1)
            blocks[cur] = dict(total=float(h.group(2)), rows=[])
            continue
        r = re.match(r"\s+blk\s+(\d+) rec/n ([\d.]+) route (\S+) m/n ([\d.]+)\s+shipped ([\d.]+)\s+open ([\d.]+)", ln)
        if r and cur:
            blocks[cur]["rows"].append(dict(blk=int(r.group(1)), rec_n=float(r.group(2)), route=r.group(3),
                                            m_n=float(r.group(4)), shipped=float(r.group(5)),
                                            open=float(r.group(6))))
    return blocks


def admits(m_n, m_rec, lit_share, cap=0.30, per_rec=2.0, gate=None):
    """Cap'(m, r, n) = m <= cap n && m <= per_rec x records, behind #3940's literal gate (None: no gate).
    DENSE_M's 256,000 is taken as dropped (three d blocks keep 260-272 k rows)."""
    if gate is not None and lit_share > gate:
        return False, "gate"
    if m_n > cap:
        return False, "m/n"
    if m_rec > per_rec:
        return False, "m/r"
    return True, "ok"


# ---------------------------------------------------------------- D. newly admitted table
def newly():
    rows, group = [], "fit"
    for ln in (UPD / "newly-admitted-blocks.txt").read_text().splitlines():
        if ln.startswith("held out: git log"):
            group = "heldout-text"
        elif ln.startswith("held out: RDF"):
            group = "heldout-rdf"
        r = re.match(r"m/n ([\d.]+) r/n ([\d.]+) m/r ([\d.]+) (\S+)\s+m (\d+) open/seg ([\d.]+) seg ([\d.]+)ms", ln)
        if r:
            rows.append(dict(group=group, m_n=float(r.group(1)), r_n=float(r.group(2)), m_r=float(r.group(3)),
                             tag=r.group(4), m=int(r.group(5)), ratio=float(r.group(6)), seg=float(r.group(7))))
    return rows


def main():
    res = {}
    ranks = src("src/runs/ranks.rs")
    outq = src("src/open/outq.rs")
    openrs = src("src/open.rs")
    chunk, stride = int(const(outq, "CHUNK")), int(const(outq, "STRIDE"))
    res["source"] = dict(MIN_SHARE=const(ranks, "MIN_SHARE"), MAX_LITERALS=const(ranks, "MAX_LITERALS"),
                         SPARE=const(ranks, "SPARE"), CHUNK=chunk, STRIDE=stride,
                         DENSE_M=const(openrs, "DENSE_M"), DENSE_M_RATIO=const(openrs, "DENSE_M_RATIO"),
                         max_literals_comment=[ln.strip() for ln in ranks.splitlines()[20:25]])
    print("== source constants at", PIN)
    for k, v in res["source"].items():
        if k != "max_literals_comment":
            print(f"  {k:14s} {v}")
    print("  ranks.rs:21-25:", " ".join(res["source"]["max_literals_comment"]))

    A = section_a()
    res["A"] = A
    d12 = A["census"]["wikidata-distinct-1200"]
    rl = d12["kinds"]["rleplan/big"]
    big = rl["blocks"] + d12["kinds"]["program/big"]["blocks"]
    print("\n== A. recorded counts (census.txt, stage-prices-and-arms.txt)")
    print(f"  distinct-1200: fallback big {rl['blocks']} of {big}, {rl['bytes_pct']}% of bytes, "
          f"{rl['plan_ms']} of {d12['plan_ms']} plan ms = {100*rl['plan_ms']/d12['plan_ms']:.2f}%")
    wd = A["census"]["wikidata"]["kinds"]
    print(f"  wikidata x1: program big {wd['program/big']['blocks']}, rleplan big "
          f"{wd.get('rleplan/big', {'blocks': 0})['blocks']}")
    for f in ("d.tsv", "i_c00.tsv", "i_x1.tsv", "x1.tsv"):
        a = A["arms"][f]
        a0, a1 = a["arms"][0], a["arms"][1]
        print(f"  {f:9s} big {a['big']:4d} refused {a['refused']:3d}: refused {a0['refused_ms']:6.1f} of "
              f"{a0['total']:7.1f} ms ({100*a0['refused_ms']/a0['total']:5.2f}%); arm 1 (R = 0.31 n, 2 x records, "
              f"+ counting pass) refused part -> {a1['refused_ms']:6.1f}, saving {a0['refused_ms']-a1['refused_ms']:6.1f}"
              f" = {100*(a0['refused_ms']-a1['refused_ms'])/a0['total']:.2f}% of block time; whole arm {a1['ratio']}")

    print("\n== B. captures: try_front's admission inputs (3e28f5db ranks.rs rules) against capture meta")
    rows = section_b(chunk, stride)
    res["B"] = rows
    ok = all(r["m_front"] == r["m_meta"] == r["thin_meta"] and r["strips_front"] == r["strips_meta"] for r in rows)
    print("  tag  idx  r/n    rec/n   m/n    m/rec  lits/rec  lit_share  m front=meta  strips front=meta  chunks used/in_out")
    for r in rows:
        print(f"  {r['tag']:4s} {r['idx']:4d} {r['r']/r['n']:.4f} {r['rec_n']:.4f} {r['m_n']:.4f} {r['m_rec']:.3f}  "
              f"{r['lits_over_records']:.4f}   {r['lit_share']:.4f}    {r['m_front'] == r['m_meta'] == r['thin_meta']}"
              f"          {r['strips_front'] == r['strips_meta']}             {r['chunks_used']}/{r['chunks_in_out']}")
    dev = [r for r in rows if r["tag"] == "dev"]
    lr = sum(r["lits"] for r in dev) / sum(r["records"] for r in dev)
    lr_min = min(r["lits_over_records"] for r in dev)
    lr_max = max(r["lits_over_records"] for r in dev)
    m_safe = ((MAX_LEN + 16) // (2 * stride)) * chunk
    print(f"  all 16: front m == meta m == thin rows, front strips == meta strips: {ok}")
    print(f"  dev literal symbols / records: pooled {lr:.4f} (min {lr_min:.4f}, max {lr_max:.4f})")
    print(f"  queue capacity: in_out = (max_len+16+SPARE)/(2*STRIDE) = {rows[0]['chunks_in_out']} chunks; with <=256 "
          f"part-filled chunks a block cannot run out below m = {m_safe} = {m_safe/MAX_LEN:.4f} max_len "
          f"(0.30 n = {int(0.30*MAX_LEN)}): no capacity decline at 0.30 n")
    res["B_summary"] = dict(all_match=ok, lits_over_records_dev=lr, lr_min=lr_min, lr_max=lr_max, m_safe=m_safe)

    print("\n== C. the 21 refused distinct-1200 blocks (round1-refused.txt; VM, one worker, v0.5.35)")
    R1 = round1()
    d = R1["wikidata-distinct-1200"]
    tot = d["total"]
    all_save = sum(r["shipped"] - r["open"] for r in d["rows"])
    print(f"  {len(d['rows'])} blocks, all routes '{set(r['route'] for r in d['rows'])}' (forced Open captured on all); "
          f"shipped {sum(r['shipped'] for r in d['rows']):.1f} -> open {sum(r['open'] for r in d['rows']):.1f} ms of "
          f"{tot} block ms; saving if all admitted {all_save:.1f} = {100*all_save/tot:.2f}%")
    settings = [("Cap' 0.30n & m<=2rec, gate 16 (#3940 as is)", 0.16),
                ("Cap' 0.30n & m<=2rec, gate 17", 0.17),
                ("Cap' 0.30n & m<=2rec, gate 18", 0.18),
                ("Cap' 0.30n & m<=2rec, no gate", None)]
    res["C"] = {}
    for name, gate in settings:
        adm, save, why = [], 0.0, {}
        for r in d["rows"]:
            ls = r["rec_n"] * lr                     # literal share proxy: rec/n x lits/records (n ~ max_len)
            # m/rec is not in round 1; Wikidata dense blocks keep 1.63-1.78 rows a record (newly-admitted d rows)
            a, w = admits(r["m_n"], 1.70, ls, gate=gate)
            why[w] = why.get(w, 0) + 1
            if a:
                adm.append(r["blk"])
                save += r["shipped"] - r["open"]
        pct = 100 * save / tot
        res["C"][name] = dict(admitted=adm, refused_by=why, saving_ms_vm=save, pct_block=pct,
                              pct_call=pct * PLAN_SHARE, x1eq=pct * PLAN_SHARE / 100 * HELDOUT_CALL_X1EQ)
        print(f"  {name:44s}: admitted {len(adm):2d}/21 {why}; saving {save:5.1f} VM ms = {pct:.2f}% of block "
              f"time, {pct*PLAN_SHARE:.2f}% of call, {pct*PLAN_SHARE/100*HELDOUT_CALL_X1EQ:5.1f} ms x1-eq")
    sens = {}
    for name_r, ratio in (("min", lr_min), ("pooled", lr), ("max", lr_max)):
        att16 = sum(1 for r in d["rows"] if r["rec_n"] * ratio <= 0.16)
        top = max(r["rec_n"] for r in d["rows"]) * ratio
        sens[name_r] = dict(ratio=ratio, attempted_at_16=att16, top_lit_share=top, gap_to_runs=0.177 - top)
        print(f"  proxy {name_r:6s} lits/records {ratio:.4f}: attempted at gate 16 {att16}/21; top refused block "
              f"literal share {top:.4f}, gap to runs' 0.177 {0.177 - top:.4f}")
    res["C_sensitivity"] = sens
    t = R1["text"]
    print(f"  text (8 blocks, {t['total']} ms): rec/n " + ", ".join(f"{r['rec_n']:.3f}" for r in t["rows"]))
    newly_attempted_text = [r for r in t["rows"] if 0.16 < r["rec_n"] * lr <= 0.18]
    print(f"    blocks a gate of 18 newly sends through front-ranks pass 2 (all then refused by m/n > 0.30): "
          f"{[r['blk'] for r in newly_attempted_text]}")

    print("\n== D. newly-admitted-blocks.txt (unit-price-drift; VM one worker; open/seg per block)")
    N = newly()
    res["D"] = {}
    for gate in (0.16, 0.17, 0.18):
        acc = {}
        for r in N:
            ls = r["r_n"] * lr
            a, w = admits(r["m_n"], r["m_r"], ls, gate=gate)
            key = "wikidata-d" if r["tag"] == "d" else f"{r['group']}:{r['tag']}"
            g = acc.setdefault(key, dict(n=0, adm=0, seg=0.0, opn=0.0, losers=[], wasted_front=0))
            g["n"] += 1
            if a:
                g["adm"] += 1
                g["seg"] += r["seg"]
                g["opn"] += r["seg"] * r["ratio"]
                if r["ratio"] > 1.0:
                    g["losers"].append((r["m_n"], r["m_r"], r["ratio"]))
            elif w != "gate" and ls > 0.16:
                g["wasted_front"] += 1           # attempted under the moved gate, refused at the end check
        res["D"][f"gate {gate}"] = acc
        print(f"  gate {gate:.2f}:")
        for k, g in acc.items():
            ratio = g["opn"] / g["seg"] if g["seg"] else float("nan")
            print(f"    {k:26s} {g['adm']:2d}/{g['n']:2d} admitted, summed open/seg {ratio:.3f}"
                  f"{'' if not g['losers'] else ', losers (m/n, m/r, open/seg) ' + str(g['losers'])}"
                  f"{'' if not g['wasted_front'] else ', newly pay a refused front-ranks pass: ' + str(g['wasted_front'])}")

    # D2. a refused front-ranks attempt (pass 2: the two-cycle MTF, split and queue stores) costs about the
    # shipped MTF per record plus the queue work the inventor fitted (c = 2.58 VM ns a record, section 1.4 of
    # the inventor file; VM unit prices, stage-prices-and-arms.txt: mtf 2.861 ns/rec x1, 2.342 c00).
    lo_ns, hi_ns = 2.342 + 2.58, 2.861 + 2.58
    totals = {"fit:g_rs": 147.8, "fit:g_text": 146.3, "fit:g_data": 195.6, "heldout-rdf:x9": 481.3,
              "heldout-rdf:x8": 358.1, "heldout-rdf:x4": 414.2, "wikidata-d": 6221.4}
    print(f"\n  D2. price of a refused front-ranks pass 2: {lo_ns:.2f}-{hi_ns:.2f} VM ns a record (MTF + queue fit)")
    res["D2"] = {}
    for gate in (0.17, 0.18):
        add = {}
        for r in N:
            ls = r["r_n"] * lr
            a, w = admits(r["m_n"], r["m_r"], ls, gate=gate)
            if not a and w != "gate" and ls > 0.16:
                key = "wikidata-d" if r["tag"] == "d" else f"{r['group']}:{r['tag']}"
                recs = r["r_n"] * r["m"] / r["m_n"]
                add.setdefault(key, []).append((recs * lo_ns / 1e6, recs * hi_ns / 1e6, r["seg"]))
        res["D2"][f"gate {gate}"] = add
        print(f"    gate {gate:.2f}, blocks newly attempted then refused at the end check (wasted pass 2 added):")
        for k, v in add.items():
            lo = sum(x[0] for x in v)
            hi = sum(x[1] for x in v)
            seg = sum(x[2] for x in v)
            print(f"      {k:22s} {len(v)} block(s): +{lo:.2f}-{hi:.2f} VM ms on {seg:.2f} ms of their walk "
                  f"(+{100*lo/seg:.0f}-{100*hi/seg:.0f}%), +{100*lo/totals[k]:.2f}-{100*hi/totals[k]:.2f}% of the "
                  f"corpus total {totals[k]} ms")
    # C2. under #3940 the refused d blocks it attempts (literal share <= 16%) already pay that pass and then the
    # shipped front again; admitting them also removes it (the inventor's 'double front', UNKNOWN there)
    att = [r for r in d["rows"] if r["rec_n"] * lr <= 0.16 and r["m_n"] <= 0.30]
    rem_lo = sum(r["rec_n"] * MAX_LEN * lo_ns for r in att) / 1e6
    rem_hi = sum(r["rec_n"] * MAX_LEN * hi_ns for r in att) / 1e6
    res["C2"] = dict(blocks=len(att), removed_vm_ms=[rem_lo, rem_hi], pct_block=[100 * rem_lo / tot, 100 * rem_hi / tot])
    print(f"\n  C2. #3940's double front on the {len(att)} refused distinct-1200 blocks it attempts today: "
          f"{rem_lo:.1f}-{rem_hi:.1f} VM ms = {100*rem_lo/tot:.2f}-{100*rem_hi/tot:.2f}% of block time, removed when "
          f"they are admitted (adds to section C's saving on #3940)")

    print("\n== E. `runs` (ranks.rs:24: 'Chosen on `runs`, whose one large block has 17.7%')")
    rec_lo = 0.177                            # records >= literal symbols, so records/n >= 0.177 at n ~ max_len
    rec_model = 0.177 / 0.974                 # + about 0.005 n of 127-row record splits on its long strips (model)
    mn_lo, mn_hi = 1.57 * rec_lo, 0.31        # 1.57 rows a record (unit-price-drift README:85); R admitted it
    run = (UPD / "runs-and-counting-pass.txt").read_text().splitlines()[:3]
    res["E"] = dict(lit_share=0.177, records_n_lo=rec_lo, m_n_bracket=[mn_lo, mn_hi],
                    m_n_model=1.57 * rec_model, arm_lines=run)
    print(f"  literal share 0.177 -> records/n >= {rec_lo:.3f}; m = 1.57 records -> m/n in [{mn_lo:.4f}, {mn_hi}] "
          f"(R admitted it, so m <= 0.31 n); with ~0.005 n of record splits m/n ~ {1.57*rec_model:.3f} (model)")
    print(f"  Cap' (0.30 n, m <= 2 records) admits it unless m/n > 0.30: {mn_hi - 0.30:.2f} of the "
          f"{mn_hi - mn_lo:.3f}-wide bracket refuses it")
    print(f"  a gate that admits the d blocks at literal share {max(r['rec_n'] for r in d['rows'])*lr:.4f} "
          f"(blk 20) admits runs at 0.177 too unless set inside a {0.177 - max(r['rec_n'] for r in d['rows'])*lr:.4f} gap")
    for ln in run:
        print("  recorded:", ln.strip())

    print("\n== F. whole-dump bound and x1")
    f_ref = 0.00030                          # L267: 0 of 9,849 over 0.27 n, 95% upper 0.030% of blocks
    share = f_ref * 5.37 / ((1 - f_ref) * 1.52 + f_ref * 5.37)
    whole = share * (1 - all_save / sum(r["shipped"] for r in d["rows"]))
    res["F"] = dict(refused_frac_upper=f_ref, refused_share=share, saving_block=whole,
                    saving_x1eq=whole * PLAN_SHARE * HELDOUT_CALL_X1EQ)
    print(f"  whole dump: refused fraction <= {100*f_ref:.3f}% of full blocks -> refused share <= {100*share:.3f}% of "
          f"block time -> saving <= {100*whole:.3f}% of block time = {whole*PLAN_SHARE*HELDOUT_CALL_X1EQ:.2f} ms x1-eq")
    per_rec = 0.04 * 135.9 / 0.385 / 16_320_934 * 1e6    # #3940's measured x4 gain per record, x1 CPU ns
    x1_cap = 3 * 0.18 * MAX_LEN * per_rec / 1e6
    res["F"]["x1_gate_move_ceiling_ms"] = x1_cap
    print(f"  x1: no block over 0.27 n (233/233 Open) -> Cap' changes nothing; moving the gate from 16% to 18% can")
    print(f"      flip at most 3 of the 5 dense x1 blocks (r/n 0.151..0.206; b270 is 0.200) onto front-ranks: at #3940's")
    print(f"      measured {per_rec:.3f} ns a record (4% of x4 = 14.1 ms x1 over 16.32 M records) <= {x1_cap:.2f} ms x1")
    print(f"  bar {BAR} ms x1: ceiling {x1_cap:.2f} is {x1_cap/BAR:.3f} of the bar")

    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out" / "heldout_leg_closer_check.json").write_text(json.dumps(res, indent=1, default=float))


if __name__ == "__main__":
    main()
