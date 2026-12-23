#!/usr/bin/env python3
"""Scorer for bench-long-visit-pmu-i9: applies PREDICTIONS.md mechanically; a miss stays a miss.

  score.py COUNTS.jsonl [--time TIME_default_x1.tsv ...]
  score.py --selftest

Readings of PREDICTIONS.md fixed before the run (they restate its text, they do not change it):
  * transfer = fresh price / warm price of `real - short` user cycles (P11's ratio), capped at 1 and
    floored at 0: a fresh price above the warm one gives transfer 1.
  * "below 5% (upper CI)": Cw's upper bound is the 95th percentile of 2000 block-resamples (seed
    20261222) of sum(fix64 - sorted64 ns) / sum(visits) over the corpus's blocks in the time-mode
    file. CLOSE_AND_MERGE needs that upper bound x transfer below 0.05 on x1 and both chunks.
    NAME_CANDIDATE needs the point Cf at or above 0.05 on any corpus. A point below 0.05 with an upper
    bound at or above it, on a corpus where nothing above fires, is INCONCLUSIVE: nothing is named, nothing
    is merged on this reading, and the numbers are recorded as measured headroom.
  * Precedence: a miss of P1, P4 or P5 on any corpus (rule 3) pre-empts rules 1 and 2; a missing counter is
    UNMEASURED, never a miss. Rule 2's "P1 and P5 hold" is therefore read with P4 as rule 3 reads it.
  * The tight ceiling (fix64 - sorted64: the entry branch) decides. The looser one (real - sorted64: also
    length classes and bytes) is printed beside it and is headroom, not the decision.
  * x4 visits are 4 x the visits measured on x1 (printed against 1,708,051 from the earlier captures).

Per corpus and build: per-visit price = (counter(real) - counter(short)) / (visits x reps), with both
streams measured on the same blocks, reps, buffer state and core. Numbers are medians over repeats.
"""
import json, random, statistics, sys
from collections import defaultdict

X4_VISITS = 4 * 1_708_051  # the earlier capture's x4; the scorer uses 4 x the measured x1 visits
BOOT, SEED = 2000, 20261222
FRESH_API_MS = 143.6
THREADS = 10
MISP_CYC = 17.0

# id, text, test(m) -> (value, ok) ; each reads the dict m of derived quantities for one corpus
ITEMS = [
    ("P1", "real-short mispredicts/visit in [1.2,1.8]", "misp_pv", lambda v: 1.2 <= v <= 1.8),
    ("P2a", "sorted64-short mispredicts/visit <= 0.1", "misp_sorted_pv", lambda v: v <= 0.1),
    ("P2b", "sorted64-short cycles/visit <= 20", "cyc_sorted_pv", lambda v: v <= 20),
    ("P3", "real-short cycles/visit in [38,52]", "cyc_pv", lambda v: 38 <= v <= 52),
    ("P4", "mispredicts x17 / cycles in [0.45,0.80]", "misp_share", lambda v: 0.45 <= v <= 0.80),
    ("P5", "(fix64-sorted64)/(real-short) cycles in [0.55,0.80]", "order_share", lambda v: 0.55 <= v <= 0.80),
    ("P6", "real-hot cycles/visit <= 10", "src_pv", lambda v: v <= 10),
    ("P7a", "real-short L2 misses/visit in [1.0,3.0]", "l2m_pv", lambda v: 1.0 <= v <= 3.0),
    ("P7b", "L3 hit share of those >= 0.8", "l3_share", lambda v: v >= 0.8),
    ("P8", "b034/default real-short cycles >= 1.05", "b034_ratio", lambda v: v >= 1.05),
    ("P9", "identified ns/visit (interleaved min times) in [7.5,12.0]", "ns_pv", lambda v: 7.5 <= v <= 12.0),
    ("P10a", "fresh cycles:k per 4 KiB page in [2500,6500]", "kcyc_page", lambda v: 2500 <= v <= 6500),
    ("P10b", "cycles:k/page spread across short,real,long <= 0.10", "kcyc_spread", lambda v: v <= 0.10),
    ("P11", "|fresh-warm| user cycles of real-short per visit <= 0.10 of warm", "fresh_dev", lambda v: abs(v) <= 0.10),
    ("P12", "jcc32/default real-short cycles in [0.95,1.05]", "jcc_ratio", lambda v: 0.95 <= v <= 1.05),
]


def load(path):
    meta, recs = None, []
    for line in open(path):
        r = json.loads(line)
        if r.get("meta"):
            meta = r
        else:
            recs.append(r)
    return meta, recs


def med(x):
    x = [v for v in x if v is not None]
    return statistics.median(x) if x else None


class Table:
    def __init__(self, recs):
        self.v = defaultdict(list)    # (build,corpus,mode,stream,event) -> [per-run totals]
        self.region = {}
        self.bad = []
        for r in recs:
            k = (r["build"], r["corpus"], r["mode"], r["stream"])
            self.region[k] = r["region"]
            if not r["counts"]:
                continue
            for ev, val in r["counts"].items():
                if r["enabled"].get(ev, 100.0) < 99.5:
                    self.bad.append((k, ev, r["enabled"].get(ev)))
                    continue
                self.v[k + (ev,)].append(val)

    def c(self, b, cn, mode, s, ev):
        return med(self.v.get((b, cn, mode, s, ev), []))

    def reg(self, b, cn, mode, s):
        return self.region.get((b, cn, mode, s))

    def diff(self, b, cn, mode, s1, s0, ev):
        a, z = self.c(b, cn, mode, s1, ev), self.c(b, cn, mode, s0, ev)
        return None if a is None or z is None else a - z

    def visits(self, b, cn, mode):
        g = self.reg(b, cn, mode, "real")
        return None if not g else g["visits"] * g["reps"]


def ratio(a, b):
    return None if a is None or b in (None, 0) else a / b


def derive(t, b, cn, time_ns=None):
    m = {}
    V = t.visits(b, cn, "count-warm")
    if not V:
        return m
    pv = lambda s1, s0, ev: ratio(t.diff(b, cn, "count-warm", s1, s0, ev), V)
    m["V"] = V
    m["cyc_pv"] = pv("real", "short", "cycles")
    m["misp_pv"] = pv("real", "short", "misp_all")
    m["misp_cond_pv"] = pv("real", "short", "misp_cond")
    m["misp_sorted_pv"] = pv("sorted64", "short", "misp_all")
    m["cyc_sorted_pv"] = pv("sorted64", "short", "cycles")
    m["instr_pv"] = pv("real", "short", "instructions")
    m["order_pv"] = pv("fix64", "sorted64", "cycles")
    m["order_share"] = ratio(m["order_pv"], m["cyc_pv"])
    m["bytes_pv"] = pv("real", "fix64", "cycles")
    m["src_pv"] = pv("real", "hot", "cycles")
    m["misp_share"] = None if m["misp_pv"] is None or not m["cyc_pv"] else m["misp_pv"] * MISP_CYC / m["cyc_pv"]
    m["recovery_pv"] = pv("real", "short", "recovery_cyc")
    m["l2m_pv"] = pv("real", "short", "ml_l2_miss")
    m["l3_share"] = ratio(t.diff(b, cn, "count-warm", "real", "short", "ml_l3_hit"), t.diff(b, cn, "count-warm", "real", "short", "ml_l2_miss"))
    m["l1m_pv"] = pv("real", "short", "ml_l1_miss")
    m["stall_mem_pv"] = pv("real", "short", "stall_mem")
    m["sb_pv"] = pv("real", "short", "rs_sb")
    m["sf_pv"] = pv("real", "short", "ld_sf_block")
    m["split_st_pv"] = pv("real", "short", "split_st")
    m["uops_pv"] = pv("real", "short", "uops_ret")
    cy, tc = t.c(b, cn, "count-warm", "real", "cycles"), t.c(b, cn, "count-warm", "real", "task-clock")
    m["ghz"] = None if not cy or not tc else cy / (tc * 1e6)   # perf -x, prints task-clock in msec
    m["ns_cyc"] = None if not m["ghz"] or m["cyc_pv"] is None else m["cyc_pv"] / m["ghz"]
    m["ns_pv"] = time_ns if time_ns is not None else m["ns_cyc"]
    # fresh accounting
    F = t.visits(b, cn, "count-fresh")
    ks = []
    for s in ("short", "real", "long"):
        g = t.reg(b, cn, "count-fresh", s)
        kc = t.c(b, cn, "count-fresh", s, "cycles:k")
        if g and kc:
            ks.append(kc / (g["out_bytes"] * g["reps"] / 4096))
    if len(ks) == 3:
        m["kcyc_page"] = med(ks)
        m["kcyc_spread"] = (max(ks) - min(ks)) / med(ks)
        m["kcyc_pages"] = ks
    if F:
        fu = ratio(t.diff(b, cn, "count-fresh", "real", "short", "cycles:u"), F)
        wu = m["cyc_pv"] if t.c(b, cn, "count-warm", "real", "cycles:u") is None else ratio(t.diff(b, cn, "count-warm", "real", "short", "cycles:u"), V)
        m["fresh_user_pv"], m["warm_user_pv"] = fu, wu
        m["fresh_dev"] = None if fu is None or not wu else (fu - wu) / wu
        m["minflt_page"] = ratio(t.c(b, cn, "count-fresh", "real", "minor-faults"), (t.reg(b, cn, "count-fresh", "real") or {}).get("out_bytes", 0) * (t.reg(b, cn, "count-fresh", "real") or {"reps": 1})["reps"] / 4096)
        m["rfo_pv"] = ratio(t.diff(b, cn, "count-fresh", "real", "short", "l2rq_all_rfo"), F)
    return m


def transfer(m):
    fd = m.get("fresh_dev")
    return 1.0 if fd is None else max(0.0, min(1.0, 1.0 + fd))


def boot_upper(d, v):
    """95th percentile of sum(d)/sum(v) over block resamples; d, v per block."""
    rng, n, out = random.Random(SEED), len(d), []
    for _ in range(BOOT):
        idx = [rng.randrange(n) for _ in range(n)]
        out.append(sum(d[i] for i in idx) / sum(v[i] for i in idx))
    out.sort()
    return out[int(0.95 * BOOT) - 1]


def decide(ms, x4=None):
    """ms: {corpus: derived default-build dict with ns_ctl} -> (verdict, text)"""
    x4 = x4 or X4_VISITS
    cw_of = lambda ns: x4 * ns * 1e-6 / THREADS / FRESH_API_MS
    for m in ms.values():
        if m.get("ns_ctl") is None:
            return "UNMEASURED", "no control-flow price (no time data)"
    if any(ms[c].get("held") is None for c in ms):
        return "UNMEASURED", "P1, P4 or P5 has no counter data (no PMU on this host); time-only: " + "; ".join(
            f"{c}: ctl {m['ns_ctl']:.2f} ns/visit, Cw {cw_of(m['ns_ctl']):.3f}" for c, m in ms.items())
    rows = []
    for cn, m in ms.items():
        tr = transfer(m)
        up = m.get("ns_ctl_up", m["ns_ctl"])
        rows.append((cn, m["ns_ctl"], cw_of(m["ns_ctl"]), tr, cw_of(m["ns_ctl"]) * tr, cw_of(up) * tr, cw_of(m.get("ns_loose", m["ns_ctl"])) * tr))
    text = "; ".join(f"{cn}: ctl {n:.2f} ns/visit, Cw {cw:.3f}, transfer {tr:.2f}, Cf {c:.3f} (upper {u:.3f}; looser real-sorted64 {lo:.3f})" for cn, n, cw, tr, c, u, lo in rows)
    if not all(ms[c]["held"] for c in ms):
        return "EXPLANATION_REJECTED", text + " (P1/P4/P5 did not all hold)"
    if any(r[4] >= 0.05 for r in rows):
        return "NAME_CANDIDATE", text
    if all(r[5] < 0.05 for r in rows):
        return "CLOSE_AND_MERGE", text
    return "INCONCLUSIVE", text + " (point below 0.05, upper bound at or above it: nothing named, headroom recorded)"


def report(path, time_files):
    meta, recs = load(path)
    t = Table(recs)
    out = [f"counts: {len(recs)} runs; PMU: {meta['pmu'] if meta else '?'}", ""]
    if t.bad:
        out.append(f"REFUSED {len(t.bad)} multiplexed counter readings, e.g. {t.bad[0]}")
    tn = {}
    for tf in time_files:
        b, cn = tf.rsplit("/", 1)[-1].replace("time_", "").replace(".tsv", "").split("_", 1)
        rows = defaultdict(dict)
        for ln in open(tf).read().splitlines()[1:]:
            f = ln.split("\t")
            rows[int(f[0])][f[1]] = (int(f[2]), int(f[3]), int(f[5]))
        blk = [r for r in rows.values() if r["real"][2]]
        per = lambda a, z: med([(r[a][0] - r[z][0]) / r["real"][2] for r in blk])
        v = [r["real"][2] for r in blk]
        d_ctl = [r["fix64"][0] - r["sorted64"][0] for r in blk]
        d_loose = [r["real"][0] - r["sorted64"][0] for r in blk]
        tn[(b, cn)] = dict(ns=per("real", "short"), ctl=sum(d_ctl) / sum(v), ctl_up=boot_upper(d_ctl, v), loose=sum(d_loose) / sum(v),
                           fresh=med([(r["real"][1] - r["short"][1]) / r["real"][2] for r in blk]), blocks=len(blk), visits=sum(v))
    ms, held = {}, {}
    for b, cn in sorted({(r["build"], r["corpus"]) for r in recs if r["mode"] == "count-warm"}):
        m = derive(t, b, cn, (tn.get((b, cn)) or {}).get("ns"))
        if tn.get((b, cn)):
            m["ns_ctl"] = tn[(b, cn)]["ctl"]
            m["ns_ctl_up"] = tn[(b, cn)]["ctl_up"]
            m["ns_loose"] = tn[(b, cn)]["loose"]
            m["blocks_timed"], m["visits_timed"] = tn[(b, cn)]["blocks"], tn[(b, cn)]["visits"]
            m["fresh_ns_pv"] = tn[(b, cn)]["fresh"]
        elif m.get("order_pv") is not None and m.get("ghz"):
            m["ns_ctl"] = m["order_pv"] / m["ghz"]
        ms[(b, cn)] = m
    for (b, cn), m in ms.items():
        if b == "b034":
            continue
        d = ms.get(("default", cn), {})
        if b == "default" and ("b034", cn) in ms and ms[("b034", cn)].get("cyc_pv") and m.get("cyc_pv"):
            m["b034_ratio"] = ms[("b034", cn)]["cyc_pv"] / m["cyc_pv"]
        if b == "jcc32" and d.get("cyc_pv") and m.get("cyc_pv"):
            ms[("default", cn)]["jcc_ratio"] = m["cyc_pv"] / d["cyc_pv"]
    wins = {}
    for (b, cn), m in sorted(ms.items()):
        out.append(f"== {b} / {cn}: V={m.get('V')}")
        for k in sorted(m):
            if k not in ("V",):
                v = m[k]
                out.append(f"   {k:16s} {v:.4g}" if isinstance(v, (int, float)) else f"   {k:16s} {v}")
        if b == "default":
            res = []
            for pid, text, key, test in ITEMS:
                v = m.get(key)
                res.append((pid, text, v, None if v is None else bool(test(v))))
            out.append("   -- predictions")
            for pid, text, v, ok in res:
                out.append(f"   {pid:5s} {'HIT ' if ok else ('MISS' if ok is False else 'N/A ')} {text}: {'-' if v is None else format(v, '.4g')}")
            kp = {r[0]: r[3] for r in res}
            m["held"] = None if any(kp.get(k) is None for k in ("P1", "P4", "P5")) else bool(kp["P1"] and kp["P4"] and kp["P5"])
            wins[cn] = m
    x1v = (ms.get(("default", "x1")) or {}).get("visits_timed")
    x4 = 4 * x1v if x1v else None
    if x1v:
        out.append(f"x1 visits measured {x1v} (earlier captures 1,708,051); x4 visits used {x4}")
    verdict, text = decide(wins, x4) if wins else ("UNMEASURED", "no default-build counts")
    out += ["", f"VERDICT {verdict}: {text}"]
    return "\n".join(out), verdict


def selftest():
    import tempfile, os
    def rec(b, cn, mode, s, V, reps, cnt, bytes_=900000):
        base = {"cycles": 1e6, "instructions": 3e6, "task-clock": 1e6 / 4.7, "cycles:u": 1e6, "cycles:k": 0, "minor-faults": 0}
        base.update(cnt)
        base["task-clock"] = base["cycles"] / 4.7 / 1e6  # perf prints msec
        return {"build": b, "corpus": cn, "mode": mode, "stream": s, "rep": 0, "group": "x", "counts": base, "enabled": {k: 100.0 for k in base},
                "region": {"visits": V if s not in ("short",) else 0, "reps": reps, "blocks": 1, "out_bytes": bytes_, "codes": 1}}
    def build(misp, cyc, ctl_cyc, sorted_misp=0.05):
        V, R = 10000, 2
        n = V * R
        rs = []
        for b, k in (("default", 1.0), ("jcc32", 1.01), ("b034", 1.1)):
            for s, c, mp in (("short", 0, 0), ("real", cyc * k, misp), ("sorted64", 10, sorted_misp), ("fix64", 10 + ctl_cyc, misp * 0.9), ("hot", cyc * k - 2, misp), ("long", cyc, misp), ("per", cyc, misp)):
                rs.append(rec(b, "x1", "count-warm", s, V, R, {"cycles": 1e6 + c * n, "misp_all": 100 + mp * n, "ml_l2_miss": 2.0 * n * (s == "real"), "ml_l3_hit": 1.8 * n * (s == "real")}))
            if b != "b034":
                for s in ("short", "real", "long"):
                    rs.append(rec(b, "x1", "count-fresh", s, V, 1, {"cycles:k": 4000 * (900000 / 4096), "cycles:u": 1e6 + (cyc * k * V if s == "real" else 0)}))
        return rs
    cases = {"CLOSE_AND_MERGE": build(1.4, 45, 27), "EXPLANATION_REJECTED": build(0.4, 45, 10), "NAME_CANDIDATE": build(1.8, 66, 50)}
    for want, rs in cases.items():
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as f:
            f.write(json.dumps({"meta": True, "pmu": {"br": True}}) + "\n")
            for r in rs:
                f.write(json.dumps(r) + "\n")
        text, verdict = report(f.name, [])
        os.unlink(f.name)
        assert verdict == want, (want, verdict, text[-700:])
    # the frozen transfer: a fresh price above the warm one gives 1 (review of #3877, blocking item 1)
    assert transfer({"fresh_dev": 0.10}) == 1.0 and abs(transfer({"fresh_dev": -0.10}) - 0.9) < 1e-12 and transfer({}) == 1.0
    ns_for = lambda cw: cw * THREADS * FRESH_API_MS * 1e6 / X4_VISITS
    def three(point, upper, fd):
        return {c: {"ns_ctl": ns_for(point), "ns_ctl_up": ns_for(upper), "fresh_dev": fd, "held": True} for c in ("x1", "c00", "c07")}
    assert decide(three(0.052, 0.052, 0.10))[0] == "NAME_CANDIDATE"          # not cut by a higher fresh price
    assert decide(three(0.040, 0.047, 0.0))[0] == "CLOSE_AND_MERGE"
    assert decide(three(0.047, 0.056, 0.0))[0] == "INCONCLUSIVE"            # point under, upper over
    assert decide(three(0.040, 0.047, -0.10))[0] == "CLOSE_AND_MERGE"       # lower fresh price only lowers Cf
    m = three(0.052, 0.052, 0.0)
    m["c00"]["held"] = False
    assert decide(m)[0] == "EXPLANATION_REJECTED"                          # rule 3 pre-empts rule 2
    assert abs(boot_upper([5.0] * 9, [1] * 9) - 5.0) < 1e-9
    d, v = [float(x) for x in range(1, 41)], [1] * 40
    assert sum(d) / sum(v) < boot_upper(d, v) < max(d)
    print("score.py selftest: ok (close/merge, explanation rejected, name candidate, transfer, inconclusive, bootstrap)")


if __name__ == "__main__":
    if sys.argv[1] == "--selftest":
        selftest()
    else:
        args = sys.argv[2:]
        tf = [args[i + 1] for i, a in enumerate(args) if a == "--time"]
        text, verdict = report(sys.argv[1], tf)
        print(text)
