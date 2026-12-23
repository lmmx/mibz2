#!/usr/bin/env python3
"""Scorer for bench-contended-first-touch-i9. The rule below is frozen with PREDICTIONS.md before any run.

  score.py RUN.jsonl          print the readings, the predictions and one VERDICT line
  score.py --selftest         synthetic data for every verdict class and the arithmetic

Definitions (all from the probe's own brackets; user and kernel CPU are perf's cycles:u and cycles:k, the rusage
user/system split is tick-sampled and only printed):
  pages(c)      the fresh cell's mapped pages (the same bytes in every micro cell: x1's block lengths four times,
                838,765,216 B, 204,777 pages; the real x4 output is 838,800,784 B)
  kappa(c)      (cycles:k fresh - cycles:k populated) / pages        kernel cycles per first-touched page
  upsilon(c)    (cycles:u fresh - cycles:u populated) / pages        user cycles per page that first touch adds
  f(c)          (cycles:u + cycles:k) / task-clock                   GHz actually run at in that cell
  F(c)          wall(fresh) - wall(populated), ms                    first touch on the critical path
  ideal(c)      pages (kappa1 + upsilon1) / f(c) / W, ms             the single-worker price shared W ways at this clock
                (kappa1 and upsilon1 from the unpaced W=1 shared cells: the paced cells' user counts hold the spin)
  E(c)          F(c) - ideal(c), ms                                  what running W workers adds beyond that price
c* is W=10, shared, burst pace (decode_parallel's shape: compute, then a block's worth of first-touch writes).
A run is void (UNMEASURED) when a micro cell shows AnonHugePages above zero, or W=1 shared fresh takes fewer than
0.9 minor faults per page (huge pages or multi-size THP in play), whatever else it shows.
Frozen rule (TAU = 3.0 ms, about 2% of the 143.6 ms fresh call; BAR = 7.18 ms, 5%):
  1. a needed reading missing                                              UNMEASURED
  2. E(c*) < TAU: contention does not explain the excess. q = kappa_in / kappa(c*) where kappa_in is the in-situ
       10-thread call's cycles:k per minor fault. q <= 1.25                NO_CONTENTION_UNAVOIDABLE (STOP; bound F(c*))
       q > 1.25: A = (K_in - kappa(c*) x faults_in) / f / 10, ms of kernel work the memory path does not reproduce;
       A >= BAR and, in the in-situ profile, the larger of unmap/other exceeds the same group's share in the c*
       micro profile by at least 15 points of kernel samples             UNEXPLAINED_KERNEL_WORK (nominate that group)
       A >= BAR and neither group does, or no kernel profile exists        UNEXPLAINED_UNNAMED (nothing nominated; A recorded)
       (symbols resolve only where kptr_restrict allows: the i9's first attempt found 1 and spent no measurement; without
       a profile the lock shares are absent, rho <= 0.7 still reads CONTENTION_MAPPING, and rho >= 0.9 reads UNMEASURED)
       (the in-situ bracket closes before the result is freed; the free is counted in its own cell and only reported)
       A < BAR                                                             NO_CONTENTION_UNAVOIDABLE (STOP; bound F + A)
  3. E(c*) >= TAU: rho = E(separate, W=10, burst) / E(c*)
       rho <= 0.7                                                          CONTENTION_MAPPING   (nominate; gain E - E_sep)
       rho >= 0.9 and lock share of c* kernel samples >= 10%               CONTENTION_ALLOCATOR (nominate; gain E)
       rho >= 0.9, lock share < 10%, and the unpaced W=10 shared fresh cell's memory-controller rate is at least
       70% of the highest rate in any unpaced cell                         BANDWIDTH       (nominate; gain E)
       (c* itself is spin-paced and its time-averaged rate is low by construction, so bandwidth is read at the stress
       cell; the populated arm also reads for ownership and writes back, so bandwidth pressure raises both walls and can
       hide in F and E: when the unpaced fresh and populated W=10 walls are both at that rate, it is reported as such)
       otherwise                                                           MIXED (nothing nominated)
     A nomination below BAR (gain < 7.18 ms) is STOP with the gain recorded, not a candidate.
"""
import json, math, random, re, statistics, sys

BURST = 4500
W_ALL = [1, 2, 4, 6, 8, 10]
FRESH_API_MS = 143.6
TAU_MS = 3.0
BAR_MS = 0.05 * FRESH_API_MS
SCALE = {"B": 1, "KiB": 2**10, "MiB": 2**20, "GiB": 2**30, "": 64}
LOCK = re.compile(r"native_queued_spin_lock_slowpath|queued_spin_lock|_raw_spin_lock|osq_lock|rwsem|down_read|up_read|down_write|up_write|mutex_lock|__lock_text")
ZERO = re.compile(r"clear_page|clear_huge|clear_user|memset|zero_user|folio_zero")
ALLOC = re.compile(r"get_page_from_freelist|rmqueue|__rmqueue|free_pcppages|free_unref|__alloc_pages|alloc_pages|prep_new_page|post_alloc_hook|__free_pages|free_one_page|__pcp")
# the fault path is tested before the unmap path (a name such as lock_vma_under_rcu or vma_alloc_folio is the fault's)
FAULT = re.compile(r"exc_page_fault|asm_exc_page_fault|do_user_addr_fault|handle_mm_fault|do_anonymous_page|alloc_anon_folio|handle_pte_fault|lru_|folio_add|page_add|set_pte|mem_cgroup|memcg|__mod_|charge|folio_batch|__pte_offset_map|pte_offset|pte_alloc|rmap|lock_vma|vma_alloc|__do_fault|irqentry|error_entry|error_return|sync_regs|do_pte_missing|do_wp|native_irq_return|mas_walk|mtree_range_walk|mas_|__rcu_read|rcu_read_|rcu_all_qs|__handle_mm|follow_page|find_vma|count_memcg|lruvec|vm_normal_page|check_stack|get_vma|vma_start_read|uprobe|mmap_lock")
UNMAP = re.compile(r"zap_|unmap_|free_pages_and_swap_cache|tlb_|release_pages|folios_put|exit_mmap|__folio_put|free_swap|__mmdrop|munmap|remove_vma|free_pgtables|free_pgd|unlink_|vma_complete|vma_merge|mmput|__mmput|do_exit")


def med(x):
    return statistics.median(x) if x else None


def cell(w, m, p, pace):
    return f"micro-w{w}-{m}-{p}-p{int(pace)}"


def load(path):
    recs = [json.loads(l) for l in open(path)]
    meta, recs = recs[0], recs[1:]
    return meta, recs


class Data:
    def __init__(self, meta, recs):
        self.meta = meta
        self.t = {}  # cell -> [result]
        self.c = {}  # (cell, group) -> {event: [values]}
        self.en = {}  # (cell, group) -> min enabled
        self.prof = {}  # cell -> [profile text]
        self.imc = {}  # cell -> [(read_bytes, write_bytes)]
        self.load = []
        self.failed = 0
        self.huge_kb = 0
        for r in recs:
            self.load.append(r.get("load1", 0))
            if "failed" in r:
                self.failed += 1
                continue
            if isinstance(r.get("result"), dict):
                self.huge_kb = max(self.huge_kb, r["result"].get("anon_huge_kb", 0) or 0)
            if r["phase"] == "time":
                self.t.setdefault(r["cell"], []).append(r["result"])
            elif r["phase"] == "count" and r.get("counts"):
                d = self.c.setdefault((r["cell"], r["group"]), {})
                for k, v in r["counts"].items():
                    d.setdefault(k, []).append(v)
                self.en[(r["cell"], r["group"])] = min([self.en.get((r["cell"], r["group"]), 100.0)] + [x for x in (r.get("enabled") or {}).values() if x is not None])
                self.c[(r["cell"], r["group"])].setdefault("_res", []).append(r["result"])
            elif r["phase"] == "imc" and r.get("counts"):
                b = {}
                for line in r.get("imc_units", []):
                    p = line.split(",")
                    try:
                        b["reads" if "data_reads" in p[2] else "writes"] = float(p[0]) * SCALE.get(p[1], 1)
                    except (ValueError, IndexError):  # <not counted>, <not supported>
                        pass
                if len(b) == 2:
                    self.imc.setdefault(r["cell"], []).append((b["reads"], b["writes"]))
            elif r["phase"] == "profile":
                self.prof.setdefault(r["cell"], []).append(r.get("profile", ""))

    def wall_ms(self, c):
        xs = [x["wall_us"] / 1000 for x in self.t.get(c, [])] if c.startswith("micro") else [x["call_us"] / 1000 for x in self.t.get(c, [])]
        return xs

    def ev(self, c, g, e):
        v = self.c.get((c, g), {}).get(e)
        return med([x for x in v if x is not None]) if v else None

    def pages(self, c):
        rs = self.t.get(c) or [x for x in self.c.get((c, "priv"), {}).get("_res", [])]
        return rs[0].get("map_pages") if rs else None


def profile_shares(texts):
    """mean over the profile runs of each group's share of kernel samples (percent of the listed symbols)"""
    out = []
    for t in texts:
        tot = 0.0
        g = dict(lock=0.0, zero=0.0, alloc=0.0, unmap=0.0, fault=0.0, other=0.0)
        for line in t.splitlines():
            m = re.match(r"\s*([\d.]+)%\s+\[k\]\s+(\S+)", line)
            if not m:
                continue
            pct, sym = float(m.group(1)), m.group(2)
            tot += pct
            key = "lock" if LOCK.search(sym) else "zero" if ZERO.search(sym) else "alloc" if ALLOC.search(sym) else "fault" if FAULT.search(sym) else "unmap" if UNMAP.search(sym) else "other"
            g[key] += pct
        if tot > 0:
            out.append({k: 100 * v / tot for k, v in g.items()})
    if not out:
        return None
    return {k: statistics.mean(o[k] for o in out) for k in out[0]}


def kappa_upsilon(d, w, m, pace):
    f, p = cell(w, m, "fresh", pace), cell(w, m, "populated", pace)
    pg = d.pages(f)
    kf, kp = d.ev(f, "priv", "cycles:k"), d.ev(p, "priv", "cycles:k")
    uf, up = d.ev(f, "priv", "cycles:u"), d.ev(p, "priv", "cycles:u")
    tf = d.ev(f, "priv", "task-clock")
    if None in (pg, kf, kp, uf, up, tf) or tf <= 0:
        return None
    ghz = (uf + kf) / (tf * 1e6)  # task-clock in ms
    mf = d.ev(f, "priv", "minor-faults")
    return dict(kappa=(kf - kp) / pg, upsilon=(uf - up) / pg, ghz=ghz, pages=pg, faults_per_page=(mf / pg) if mf else None)


def wall_pair(d, w, m, pace):
    f, p = d.wall_ms(cell(w, m, "fresh", pace)), d.wall_ms(cell(w, m, "populated", pace))
    return (med(f), med(p), f, p) if f and p else None


def excess(d, w, m, pace, seed=20261223, boot=0):
    """(F, ideal, E[, (lo, hi)]) in ms, or None"""
    ku = kappa_upsilon(d, w, m, pace)
    k1 = kappa_upsilon(d, 1, "shared", 0)  # unpaced: the paced cells' user counts hold the spin
    wp = wall_pair(d, w, m, pace)
    if not (ku and k1 and wp):
        return None
    ideal = ku["pages"] * (k1["kappa"] + k1["upsilon"]) / (ku["ghz"] * 1e9) / w * 1e3
    F = wp[0] - wp[1]
    out = [F, ideal, F - ideal]
    if boot:
        rng = random.Random(seed)
        es = []
        for _ in range(boot):
            a = med([rng.choice(wp[2]) for _ in wp[2]])
            b = med([rng.choice(wp[3]) for _ in wp[3]])
            es.append(a - b - ideal)
        es.sort()
        out.append((es[int(0.05 * boot)], es[int(0.95 * boot)]))
    return out


def imc_rate(d, c):
    v = d.imc.get(c)
    if not v:
        return None
    r, w = med([x[0] for x in v]), med([x[1] for x in v])
    wall = med(d.wall_ms(c))
    return (r, w, (r + w) / (wall / 1e3) if wall else None)


def void_reason(d):
    if d.huge_kb > 0:
        return f"AnonHugePages {d.huge_kb} kB in a cell: huge pages in play, the run is void"
    k1 = kappa_upsilon(d, 1, "shared", 0)
    if k1 and k1["faults_per_page"] is not None and k1["faults_per_page"] < 0.9:
        return f"{k1['faults_per_page']:.2f} minor faults per page at W=1: multi-size huge pages in play, the run is void"
    return None


def decide(d):
    v = void_reason(d)
    if v:
        return "UNMEASURED", v
    star = cell(10, "shared", "fresh", BURST)
    ex = excess(d, 10, "shared", BURST, boot=2000)
    kcu = kappa_upsilon(d, 10, "shared", BURST)
    if ex is None or kcu is None:
        return "UNMEASURED", "a needed reading is missing (counters or timings for W=1 unpaced and W=10 burst, shared)"
    E, F = ex[2], ex[0]
    lo, hi = ex[3]
    kc = kcu["kappa"]
    sep = excess(d, 10, "separate", BURST)
    ins = "insitu-10"
    kin, ft, fl = d.ev(ins, "priv", "cycles:k"), d.ev(ins, "priv", "minor-faults"), d.ev(ins, "priv", "task-clock")
    ku_in = d.ev(ins, "priv", "cycles:u")
    q = A = None
    if None not in (kin, ft, fl, ku_in) and ft > 0 and fl > 0:
        q = (kin / ft) / kc
        ghz = (kin + ku_in) / (fl * 1e6)
        A = (kin - kc * ft) / (ghz * 1e9) / 10 * 1e3
    text = f"E(c*)={E:.1f} ms (90% [{lo:.1f}, {hi:.1f}]), F(c*)={F:.1f} ms, q={'n/a' if q is None else f'{q:.2f}'}, A={'n/a' if A is None else f'{A:.1f}'} ms"
    if lo < TAU_MS <= hi:
        text += " [the interval straddles TAU: the median decides, stated]"
    if E < TAU_MS:
        if q is None:
            return "UNMEASURED", text + " (in-situ counters missing)"
        if q <= 1.25:
            return "NO_CONTENTION_UNAVOIDABLE", text + f"; STOP, first touch on the critical path is {F:.1f} ms"
        if A < BAR_MS:
            return "NO_CONTENTION_UNAVOIDABLE", text + f"; STOP, bound {F + max(A, 0):.1f} ms"
        ish, msh = profile_shares(d.prof.get(ins, [])), profile_shares(d.prof.get(star, []))
        if ish is None or msh is None:  # kernel addresses hidden from this user: nothing can be named, nothing is nominated
            return "UNEXPLAINED_UNNAMED", text + "; no kernel profile (symbols unresolved), nothing nominated, the residual is recorded"
        excess_pts = {k: ish[k] - msh[k] for k in ("unmap", "other")}
        nonfault = max(excess_pts, key=excess_pts.get)
        if excess_pts[nonfault] >= 15:
            return "UNEXPLAINED_KERNEL_WORK", text + f"; nominate the in-situ {nonfault} group ({excess_pts[nonfault]:.0f} points above the micro c* share)"
        return "UNEXPLAINED_UNNAMED", text + "; nothing nominated, the residual is recorded"
    if sep is None:
        return "UNMEASURED", text + " (separate-mapping cell missing)"
    rho = sep[2] / E
    sh = profile_shares(d.prof.get(star, []))
    lock = None if sh is None else sh["lock"]
    text += f", rho={rho:.2f}, lock={'n/a' if lock is None else f'{lock:.0f}%'}"
    if rho <= 0.7:
        gain, cls = E - sep[2], "CONTENTION_MAPPING"
    elif lock is None:
        return "UNMEASURED", text + " (kernel profile missing)"
    elif rho >= 0.9 and lock >= 10:
        gain, cls = E, "CONTENTION_ALLOCATOR"
    elif rho >= 0.9:
        unpaced = [c for c in d.imc if c.endswith("-p0")]
        rates = {c: imc_rate(d, c) for c in unpaced}
        top = max((x[2] for x in rates.values() if x and x[2]), default=None)
        mine = rates.get(cell(10, "shared", "fresh", 0))
        if top is None or mine is None or mine[2] is None:
            return "UNMEASURED", text + " (memory-controller counters missing)"
        if mine[2] >= 0.7 * top:
            gain, cls = E, "BANDWIDTH"
            text += f", unpaced W=10 fresh {mine[2] / 1e9:.1f} GB/s of top {top / 1e9:.1f}"
        else:
            return "MIXED", text
    else:
        return "MIXED", text
    if gain < BAR_MS:
        return cls, text + f"; gain {gain:.1f} ms is below the {BAR_MS:.1f} ms bar: STOP, recorded"
    return cls, text + f"; nominate, gain {gain:.1f} ms"


def fmt(x, n=2):
    return "n/a" if x is None else f"{x:.{n}f}"


def predictions(d):
    out = []

    def chk(name, desc, v, lo, hi):
        ok = v is not None and lo <= v <= hi
        out.append(f"   {name:4} {'HIT ' if ok else 'MISS' if v is not None else 'N/A '} {desc}: {fmt(v, 3)} in [{lo}, {hi}]")

    k1 = kappa_upsilon(d, 1, "shared", 0)
    chk("Q1", "kappa1, kernel cycles per fresh page (W=1 shared, unpaced)", k1 and k1["kappa"], 2800, 3500)
    chk("Q2", "upsilon1, user cycles per page first touch adds (negative if the fresh copy hits lines the kernel just zeroed)", k1 and k1["upsilon"], -1500, 1300)
    pp = [d.ev(cell(1, m, "populated", p), "priv", "cycles:k") for m in ("shared", "separate") for p in (0, BURST)]
    pg = d.pages(cell(1, "shared", "populated", 0))
    chk("Q3", "populated arm kernel cycles per page (W=1, worst of four)", (max(x for x in pp if x is not None) / pg) if pg and any(x is not None for x in pp) else None, 0, 100)
    chk("Q4", "minor faults per fresh page (W=1)", k1 and k1["faults_per_page"], 0.98, 1.03)
    for name, pace, lo, hi in (("Q5", 0, 1.25, 2.5), ("Q6", BURST, 1.0, 1.3)):
        a, b = kappa_upsilon(d, 10, "shared", pace), kappa_upsilon(d, 1, "shared", pace)
        chk(name, f"kappa(10)/kappa(1) shared, {'unpaced' if pace == 0 else 'burst'}", a and b and a["kappa"] / b["kappa"], lo, hi)
    for pace in (0, BURST):
        a, b = kappa_upsilon(d, 10, "shared", pace), kappa_upsilon(d, 10, "separate", pace)
        chk("Q7", f"kappa separate/shared at W=10, {'unpaced' if pace == 0 else 'burst'}", a and b and b["kappa"] / a["kappa"], 0.9, 1.1)
    a, b = kappa_upsilon(d, 10, "shared", 0), kappa_upsilon(d, 1, "shared", 0)
    chk("Q8", "clock f(10)/f(1)", a and b and a["ghz"] / b["ghz"], 0.85, 0.97)
    ub, u1 = kappa_upsilon(d, 10, "shared", 0), kappa_upsilon(d, 1, "shared", 0)
    chk("Q8b", "(kappa+upsilon)(10)/(kappa+upsilon)(1), unpaced shared (total cycles per page)", ub and u1 and (ub["upsilon"] + ub["kappa"]) / (u1["upsilon"] + u1["kappa"]), 1.0, 2.5)
    s1 = profile_shares(d.prof.get(cell(1, "shared", "fresh", 0), []))
    chk("Q9", "clear_page share of kernel samples, W=1 fresh unpaced (%)", s1 and s1["zero"], 12, 40)
    chk("Q10a", "lock share, W=1 fresh unpaced (%) (at most 3)", s1 and s1["lock"], 0, 3)
    s2 = profile_shares(d.prof.get(cell(10, "shared", "fresh", 0), []))
    chk("Q10b", "lock share, W=10 shared fresh unpaced (%) (at least 12)", s2 and s2["lock"], 12, 100)
    s3 = profile_shares(d.prof.get(cell(10, "shared", "fresh", BURST), []))
    chk("Q10c", "lock share, W=10 shared fresh burst (%) (at most 6)", s3 and s3["lock"], 0, 6)
    f0, p0 = cell(10, "shared", "fresh", 0), cell(10, "shared", "populated", 0)
    i_f, i_p = imc_rate(d, f0), imc_rate(d, p0)
    if i_f and i_p:
        pgs = d.pages(f0)
        chk("Q11a", "IMC writes per page, fresh unpaced W=10 (KiB)", i_f[1] / pgs / 1024, 3.0, 4.6)
        chk("Q11b", "IMC reads/writes, fresh unpaced W=10", i_f[0] / i_f[1], 0.0, 0.5)
        chk("Q11c", "IMC reads per page, populated unpaced W=10 (KiB)", i_p[0] / pgs / 1024, 3.0, 4.6)
    else:
        out.append("   Q11  N/A  memory-controller counters not measured")
    wf, wp = wall_pair(d, 10, "shared", 0), wall_pair(d, 10, "shared", BURST)
    chk("Q12a", "wall fresh unpaced W=10 shared (ms)", wf and wf[0], 20, 60)
    chk("Q12b", "populated/fresh wall, unpaced W=10", wf and wf[1] / wf[0], 0.7, 1.6)
    ex = excess(d, 10, "shared", BURST)
    chk("Q13a", "F(c*), fresh - populated wall at burst W=10 (ms)", ex and ex[0], 6, 22)
    chk("Q13b", "E(c*) (ms)", ex and ex[2], -1, 3)
    ins = "insitu-10"
    kin, ft = d.ev(ins, "priv", "cycles:k"), d.ev(ins, "priv", "minor-faults")
    kc = kappa_upsilon(d, 10, "shared", BURST)
    chk("Q14a", "in-situ kernel CPU in the call (ms at the cell's clock)", kin and d.ev(ins, "priv", "task-clock") and kin / ((kin + d.ev(ins, "priv", "cycles:u")) / (d.ev(ins, "priv", "task-clock") * 1e6)) / 1e6, 200, 290)
    chk("Q14b", "q = in-situ kernel cycles per fault / micro kappa(c*)", (kin / ft / kc["kappa"]) if kin and ft and kc else None, 1.2, 1.9)
    sh = profile_shares(d.prof.get(ins, []))
    chk("Q15", "in-situ non-fault kernel share (unmap + other, %)", sh and sh["unmap"] + sh["other"], 10, 40)
    dr = "insitu-10-drop"
    kd, ud, td = d.ev(dr, "priv", "cycles:k"), d.ev(dr, "priv", "cycles:u"), d.ev(dr, "priv", "task-clock")
    chk("Q16", "free of the 838 MB result: kernel ms on one thread", (kd / ((kd + ud) / (td * 1e6)) / 1e6) if kd and ud is not None and td else None, 20, 90)
    return out


def report(path):
    meta, recs = load(path)
    d = Data(meta, recs)
    L = [f"run: {path}; host groups {meta['host']['groups']} imc {meta['host']['imc']} symbols {meta['host']['symbols']}; max load1 {max(d.load or [0]):.2f}"]
    L.append(f"thp: {meta['host'].get('thp', '')}; AnonHugePages max {max([x.get('anon_huge_kb', 0) for r in d.t.values() for x in r] or [0])} kB; faults/page check below")
    L.append("== per cell (medians over reps): wall ms fresh / populated, F, ideal, E; kappa, upsilon, GHz")
    for m in ("shared", "separate"):
        for pace in (0, BURST):
            for w in W_ALL:
                wp = wall_pair(d, w, m, pace)
                if not wp:
                    continue
                ku, ex = kappa_upsilon(d, w, m, pace), excess(d, w, m, pace, boot=1000)
                L.append(f"  W={w:2} {m:8} pace {pace:4}: wall {wp[0]:7.1f} / {wp[1]:7.1f}  F {wp[0] - wp[1]:6.1f}" + (f"  ideal {ex[1]:5.1f}  E {ex[2]:6.1f} [{ex[3][0]:.1f}, {ex[3][1]:.1f}]" if ex else "")
                         + (f"  kappa {ku['kappa']:6.0f} upsilon {ku['upsilon']:5.0f} GHz {ku['ghz']:.2f} faults/page {fmt(ku['faults_per_page'], 3)}" if ku else ""))
    L.append("== memory controller (bytes per page, reads / writes)")
    for c in sorted(d.imc):
        r = imc_rate(d, c)
        pg = d.pages(c)
        if r and pg:
            L.append(f"  {c}: reads {r[0] / pg / 1024:5.2f} KiB writes {r[1] / pg / 1024:5.2f} KiB rate {r[2] / 1e9:5.1f} GB/s")
    L.append("== kernel profile shares (percent of listed kernel samples): lock zero alloc unmap fault other")
    for c in sorted(d.prof):
        s = profile_shares(d.prof[c])
        if s:
            L.append(f"  {c}: " + " ".join(f"{k} {s[k]:4.1f}" for k in ("lock", "zero", "alloc", "unmap", "fault", "other")))
    L.append("== in-situ decode_parallel, first call")
    for c in ("insitu-10", "insitu-8"):
        w = d.wall_ms(c)
        if w:
            st = [x["st_us"] / 1000 for x in d.t[c]]
            fr = [x["free_us"] / 1000 for x in d.t[c]]
            L.append(f"  {c}: call {med(w):.1f} ms [{min(w):.1f}, {max(w):.1f}], system (rusage) {med(st):.0f} ms, free after {med(fr):.1f} ms, minflt {med([x['minflt'] for x in d.t[c]]):.0f}"
                     + (f", cycles:k/fault {d.ev(c, 'priv', 'cycles:k') / d.ev(c, 'priv', 'minor-faults'):.0f}" if d.ev(c, "priv", "minor-faults") else ""))
    dr = "insitu-10-drop"
    kd, ud, td = d.ev(dr, "priv", "cycles:k"), d.ev(dr, "priv", "cycles:u"), d.ev(dr, "priv", "task-clock")
    if kd and td:
        L.append(f"  free of the result (counted apart, outside the call): {kd / ((kd + (ud or 0)) / (td * 1e6)) / 1e6:.1f} ms kernel on one thread, {kd / d.pages('micro-w1-shared-fresh-p0') if d.pages('micro-w1-shared-fresh-p0') else 0:.0f} cycles per page")
    L.append("== predictions")
    L += predictions(d)
    verdict, text = decide(d)
    star = excess(d, 10, "shared", BURST)
    if star:
        L.append(f"memory-only bound: first touch on the critical path at W=10, burst, is {star[0]:.1f} ms ({100 * star[0] / FRESH_API_MS:.1f}% of the {FRESH_API_MS} ms fresh call); beyond the single-worker price {star[2]:.1f} ms")
    L.append(f"VERDICT {verdict}: {text}")
    return "\n".join(L), verdict


def _synth(kind):
    """a small synthetic run whose numbers force each verdict"""
    meta = {"meta": True, "host": {"groups": {"priv": True}, "imc": True, "symbols": True, "thp": "madvise"}}
    recs = []

    def add(phase, c, res=None, counts=None, rep=0, profile=None, imc=None):
        r = dict(phase=phase, cell=c, rep=rep, result=res or {}, group="priv" if phase == "count" else None)
        if counts:
            r["counts"] = counts
            r["enabled"] = {k: 100.0 for k in counts}
        if profile is not None:
            r["profile"] = profile
        if imc:
            r["imc_units"] = [f"{imc[0] / 2**20},MiB,uncore_imc/data_reads/,1,100", f"{imc[1] / 2**20},MiB,uncore_imc/data_writes/,1,100"]
            r["counts"] = {"r": 1, "w": 1}
        recs.append(r)

    pages = 204786
    P = dict(kappa=3100, ups=900)
    for w in (1, 10):
        for m in ("shared", "separate"):
            for pace in (0, BURST):
                for pg in ("fresh", "populated"):
                    c = cell(w, m, pg, pace)
                    ghz = 4.9
                    # E(c*) is set through the fresh wall: ideal + excess
                    ideal = pages * (P["kappa"] + P["ups"]) / (ghz * 1e9) / w * 1e3
                    exc = {"none": 0.5, "mapping": 12.0 if m == "shared" else 2.0, "alloc": 12.0, "bw": 12.0, "qhigh": 0.5, "unex": 0.5}[kind] if (w == 10 and pace == BURST) else 0.0
                    base = 100.0 if pace else 30.0
                    wall = base + (ideal + exc if pg == "fresh" else 0)
                    k = pages * P["kappa"] if pg == "fresh" else 0.0
                    u = pages * (P["ups"] + 2000) if pg == "fresh" else pages * 2000
                    for rep in range(3):
                        add("time", c, dict(wall_us=wall * 1000, map_pages=pages, anon_huge_kb=0))
                    add("count", c, dict(map_pages=pages), {"cycles:k": k, "cycles:u": u, "minor-faults": pages if pg == "fresh" else 0, "task-clock": (k + u) / ghz / 1e6})
    # in-situ
    kk = pages * P["kappa"] * (2.0 if kind in ("qhigh", "unex") else 1.0)
    for ins in ("insitu-10",):
        for rep in range(3):
            add("time", ins, dict(call_us=140000, st_us=1, free_us=1, minflt=pages))
        add("count", ins, dict(), {"cycles:k": kk, "cycles:u": 4e9, "minor-faults": pages, "task-clock": (kk + 4e9) / 4.9e6})
    lockp = "  20.0%  [k] native_queued_spin_lock_slowpath\n  30.0%  [k] clear_page_erms\n  50.0%  [k] do_anonymous_page\n" if kind in ("alloc",) else "  2.0%  [k] native_queued_spin_lock_slowpath\n  30.0%  [k] clear_page_erms\n  68.0%  [k] do_anonymous_page\n"
    add("profile", cell(10, "shared", "fresh", BURST), profile=lockp)
    nf = "  40.0%  [k] zap_pte_range\n  30.0%  [k] clear_page_erms\n  30.0%  [k] do_anonymous_page\n" if kind == "unex" else "  30.0%  [k] clear_page_erms\n  70.0%  [k] do_anonymous_page\n"
    add("profile", "insitu-10", profile=nf)
    # memory controller: the unpaced stress cells (physically consistent: the paced c* moves the same bytes over a wall
    # twice as long and is never the top rate; bandwidth is read at the unpaced W=10 fresh cell)
    fresh_u, pop_u = cell(10, "shared", "fresh", 0), cell(10, "shared", "populated", 0)
    add("imc", fresh_u, imc=(5e6, 2.2e9 if kind == "bw" else 8.4e8))
    add("imc", pop_u, imc=(8.4e8, 8.4e8))
    add("imc", cell(10, "shared", "fresh", BURST), imc=(5e6, 8.4e8))
    return meta, recs


def selftest():
    exp = {"none": "NO_CONTENTION_UNAVOIDABLE", "mapping": "CONTENTION_MAPPING", "alloc": "CONTENTION_ALLOCATOR", "bw": "BANDWIDTH", "qhigh": "UNEXPLAINED_UNNAMED", "unex": "UNEXPLAINED_KERNEL_WORK"}
    for kind, want in exp.items():
        d = Data(*_synth(kind))
        got, text = decide(d)
        # qhigh: kernel cycles per fault doubled and no non-fault group over 15% of samples: recorded, not named
        assert got == want, (kind, got, want, text)
    # symbol classes: the fault path's own names are not "unmap" or "other"
    for sym, want in (("lock_vma_under_rcu", "fault"), ("vma_alloc_folio", "fault"), ("native_irq_return_iret", "fault"), ("mas_walk", "fault"),
                      ("mtree_range_walk", "fault"), ("__rcu_read_lock", "fault"), ("alloc_anon_folio", "fault"), ("zap_pte_range", "unmap"),
                      ("remove_vma", "unmap"), ("clear_page_erms", "zero"), ("native_queued_spin_lock_slowpath", "lock"), ("rmqueue_bulk", "alloc"),
                      ("some_other_symbol", "other")):
        got = profile_shares([f"  50.0%  [k] {sym}\n"])
        top = max(got, key=got.get)
        assert top == want, (sym, got)
    # a run with huge pages in play is void, whatever it shows
    meta, recs = _synth("none")
    for r in recs:
        if r["phase"] == "time" and r["cell"] == cell(10, "shared", "fresh", BURST):
            r["result"]["anon_huge_kb"] = 4096
    assert decide(Data(meta, recs))[0] == "UNMEASURED"
    # failed jobs and a <not counted> memory-controller line are tolerated
    meta, recs = _synth("bw")
    recs.append({"phase": "time", "cell": "micro-w4-shared-fresh-p0", "failed": "rc=1", "load1": 0})
    for r in recs:
        if r["phase"] == "imc" and r["cell"] == cell(10, "shared", "populated", 0):
            r["imc_units"] = ["<not counted>,,uncore_imc/data_reads/,0,0", r["imc_units"][1]]
    assert decide(Data(meta, recs))[0] in ("UNMEASURED", "BANDWIDTH", "MIXED")
    # the fresh-cell bandwidth criterion cannot be met by the paced cell alone: no rate, no class
    meta, recs = _synth("bw")
    recs = [r for r in recs if not (r["phase"] == "imc" and r["cell"].endswith("-p0"))]
    assert decide(Data(meta, recs))[0] == "UNMEASURED"
    # without kernel symbols (kptr_restrict): a contended mapping is still named, an allocator/bandwidth split is not,
    # and a kernel-work residual is recorded unnamed
    for kind, want in (("mapping", "CONTENTION_MAPPING"), ("alloc", "UNMEASURED"), ("bw", "UNMEASURED"), ("qhigh", "UNEXPLAINED_UNNAMED"), ("unex", "UNEXPLAINED_UNNAMED"), ("none", "NO_CONTENTION_UNAVOIDABLE")):
        meta, recs = _synth(kind)
        recs = [r for r in recs if r["phase"] != "profile"]
        got = decide(Data(meta, recs))
        assert got[0] == want, (kind, got)
    d = Data(*_synth("none"))
    ex = excess(d, 10, "shared", BURST)
    assert abs(ex[2] - 0.5) < 1e-6, ex  # E recovers the injected excess
    meta, recs = _synth("none")
    recs = [r for r in recs if r["cell"] != cell(1, "shared", "fresh", 0) or r["phase"] != "count"]
    assert decide(Data(meta, recs))[0] == "UNMEASURED"
    assert abs(BAR_MS - 7.18) < 1e-9
    print("score.py selftest: ok (every verdict class, E recovers an injected excess, missing readings are UNMEASURED)")


if __name__ == "__main__":
    if "--selftest" in sys.argv:
        selftest()
    else:
        text, v = report(sys.argv[1])
        print(text)
