"""model-calibration: the corrected projectors, calibrated and scored under RULE.md.

    python3 -I rescore.py spill KLOGS OUT.tsv            correction 3's F, on m1's cells only
    python3 -I rescore.py step5 KLOGS VARIANT OUT.tsv    step 5's release model, re-priced
    python3 -I rescore.py walk DUMPS SOURCE VARIANT OUT.tsv   the settled walk, 1 and 10 workers

KLOGS: Lackey logs TAG-BLOCK.dstl and TAG.err (research/distillate/recorder/kernel_trace.sh), as
step5.py reads them. DUMPS: blockN.walk / blockN.out (recorder/distill_dump_driver.rs, `all`).
VARIANT names which corrections are on (see VARIANTS); `frozen` is step 5's / the walk's frozen
projection reproduced.
"""

import importlib.util
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
RESEARCH = HERE.parents[1]
PROJ = RESEARCH / "projectors/target/release/projectors"
DIST = RESEARCH / "distillate/target/release/distillate"

GHZ, WIDTH = 4.9, 4
# correction 1 (RULE.md): settlement's instructions a byte (Cachegrind) and its IPC (#3674's VM time)
SETTLE_IPB, SETTLE_IPC = 0.8803, 3.305
FULL_BLOCK = 900_000
# correction 2: closed-queue fit to m2's probe (fit_queue.py) and the queue's instruction rate
QUEUE = {"default": "10.89:0.309", "jcc32": "10.87:0.302"}
QUEUE_IPC_DECODE = 1.87
# K: hardware L3 references per projector L3-served record (`rescore.py scale`, m1 only; results/queue-scale.tsv)
QUEUE_SCALE = {"default": 2.722, "jcc32": 2.709}
# the earlier axes, as i9/posthoc.py defined them (busy cores; rate-matched busy cores)
L3_CORES = "1:13.265,2:13.602,4:14.337,6:15.552,8:18.827,10:29.552"
DRAM_CORES = "1:80.000,2:81.016,4:82.236,6:82.195,8:83.568,10:89.269"
RATE = 293 / 530
# correction 3's F: set by `spill` (results/spill-fit.tsv) before any scoring; read from there
SPILL_FIT = HERE / "results/spill-fit.tsv"

WALK_PER_RECORD = 4.857
STEP5_BLOCKS = [81, 83, 85, 87, 89, 91, 93, 95, 97, 99]


def spill_f(build="default"):
    for line in SPILL_FIT.read_text().splitlines():
        if line.startswith(f"F\t{build}\t"):
            return float(line.split("\t")[2])
    raise SystemExit(f"no F for {build} in {SPILL_FIT}: run `rescore.py spill` first")


def interp(curve, x):
    pts = [tuple(map(float, p.split(":"))) for p in curve.split(",")]
    for (a, va), (b, vb) in zip(pts, pts[1:]):
        if a <= x <= b:
            return va + (vb - va) * (x - a) / (b - a)
    return pts[-1][1]


def rate_matched(curve):
    return ",".join(f"{k}:{interp(curve, 1 + (k - 1) * RATE):.3f}" for k in (1, 2, 4, 6, 8, 10))


# name: (settle, l3 axis, spill F source, build, extra projector options)
VARIANTS = {
    "frozen": (False, None, None, "default", []),
    "settle": (True, None, None, "default", []),
    "queue": (False, "queue", None, "default", []),
    "spill": (False, None, "fit", "default", []),
    "settle+queue": (True, "queue", None, "default", []),
    "settle+spill": (True, None, "fit", "default", []),
    "queue+spill": (False, "queue", "fit", "default", []),
    "all": (True, "queue", "fit", "default", []),
    "all-jcc32": (True, "queue", "fit", "jcc32", []),
    "settle+queue-jcc32": (True, "queue", None, "jcc32", []),
    "all-prefetch": (True, "queue", None, "default", ["--prefetch", "stream"]),
    "cores+settle+spill": (True, "cores", "fit", "default", []),
    "k1+settle+spill": (True, "queue-k1", "fit", "default", []),
    "rate+settle+spill": (True, "rate", "fit", "default", []),
}


def options(variant, queue_ipc, f=None):
    settle, axis, spill, build, extra = VARIANTS[variant]
    o = list(extra)
    if axis == "queue":
        o += ["--l3-queue", QUEUE[build], "--queue-ipc", str(queue_ipc), "--queue-scale", str(QUEUE_SCALE[build])]
    elif axis == "queue-k1":
        o += ["--l3-queue", QUEUE[build], "--queue-ipc", str(queue_ipc)]
    elif axis == "cores":
        o += ["--l3-ns", L3_CORES, "--dram-ns", DRAM_CORES]
    elif axis == "rate":
        o += ["--l3-ns", rate_matched(L3_CORES), "--dram-ns", rate_matched(DRAM_CORES)]
    if spill == "fit":
        o += ["--dram-exposed", str(spill_f(build) if f is None else f)]
    elif f is not None:
        o += ["--dram-exposed", str(f)]
    return settle, o


def run_latency(logs, cores, opts):
    p = subprocess.run([str(PROJ), "latency", "--machine", "i9", "--cores", str(cores), "--passes", "2", *opts, *map(str, logs)],
                       capture_output=True, text=True, check=True).stdout
    est = [float(x) for x in re.findall(r"^estimate\t\d+ cycles \(([\d.]+) us", p, re.M)]
    comp = [float(x) for x in re.findall(r"^computed\tsettle\t\d+ bytes\t\d+ cycles \(([\d.]+) us\)", p, re.M)]
    sbytes = [int(x) for x in re.findall(r"^computed\tsettle\t(\d+) bytes", p, re.M)]
    q = re.search(r"^# l3-queue: ([\d.]+) requests in flight at the fixed point, L3 latency x([\d.]+)", p, re.M)
    dram = [int(l.split("\t")[6]) for l in p.splitlines() if l.startswith("front\t")]
    assert len(est) == len(logs), p[:600]
    return est, comp, sbytes, (float(q.group(1)), float(q.group(2))) if q else None, dram


# ------------------------------------------------------------------ whole-decode kernels (step 5)

def instructions(klogs, tag):
    out = {}
    for line in (Path(klogs) / f"{tag}.err").read_text().splitlines():
        m = re.match(rf"{tag}-(\d+) records by stage .*instructions \[(\d+), (\d+),", line)
        if m:
            out[int(m.group(1))] = int(m.group(3))
    return out


def kernel_price(klogs, tag, n, variant, f=None, cache={}):
    """mean per-worker (t_max, t_sum, t_mem, t_ins, dram, queue) in us, n workers sharing L3"""
    key = (klogs, tag, n, variant, f)
    if key in cache:
        return cache[key]
    settle, opts = options(variant, QUEUE_IPC_DECODE, f)
    blocks = STEP5_BLOCKS[:n]
    logs = [Path(klogs) / f"{tag}-{b}.dstl" for b in blocks]
    ins = instructions(klogs, tag)
    est, _, _, q, dram = run_latency(logs, n, ["--only", "front", *opts])
    s_ins = SETTLE_IPB * FULL_BLOCK / WIDTH / GHZ / 1e3 if settle else 0.0
    s_t = SETTLE_IPB * FULL_BLOCK / SETTLE_IPC / GHZ / 1e3 if settle else 0.0
    rows = []
    for b, tm, d in zip(blocks, est, dram):
        ti = ins[b] / WIDTH / GHZ / 1e3 - s_ins
        rows.append((max(tm, ti) + s_t, tm + ti + s_t, tm, ti, d))
    r = tuple(sum(x[i] for x in rows) / n for i in range(5)) + (q,)
    cache[key] = r
    return r


def spill(klogs, out):
    """Correction 3's F from m1 alone (RULE.md): difference in differences of cycles a decode."""
    measured = {"default": {6: 0.185e6, 7: 0.365e6}, "jcc32": {}}
    # jcc32 from m1 (results/i9-m1-cycles.tsv): Mcycles 059 1/6/7 = 7.652/7.647/7.805, 0510 = 7.787/7.603/7.638
    measured["jcc32"] = {6: ((7.647 - 7.652) - (7.603 - 7.787)) * 1e6, 7: ((7.805 - 7.652) - (7.638 - 7.787)) * 1e6}
    lines = ["# correction 3's F (RULE.md), fitted on m1 only: per-worker cycles a decode, difference in differences",
             "# [T059(n) - T059(1)] - [T0510(n) - T0510(1)], model t_mem (corrections 1 and 2 on) at F = 0, 0.5, 1, against m1",
             "kind\tbuild\tn\tF0_cycles\tF05_cycles\tF1_cycles\tprefetch_F1_cycles\tmeasured_cycles"]
    for build in ("default", "jcc32"):
        base = "settle+queue" if build == "default" else "settle+queue-jcc32"

        def tm(v, tag, k, f=None):
            _, opts = options(v, QUEUE_IPC_DECODE, f)
            logs = [Path(klogs) / f"{tag}-{blk}.dstl" for blk in STEP5_BLOCKS[:k]]
            est, *_ = run_latency(logs, k, ["--only", "front", *opts])
            return sum(est) / k * GHZ * 1e3

        def did(v, n, f=None):
            return (tm(v, "059", n, f) - tm(v, "059", 1, f)) - (tm(v, "0510", n, f) - tm(v, "0510", 1, f))

        a, b, ys = [], [], []
        for n in (6, 7):
            dd = {f: did(base, n, f) for f in (0.0, 0.5, 1.0)}
            pf = did("all-prefetch", n) if build == "default" else float("nan")
            y = measured[build][n]
            lines.append(f"dd\t{build}\t{n}\t{dd[0.0]:.0f}\t{dd[0.5]:.0f}\t{dd[1.0]:.0f}\t{pf:.0f}\t{y:.0f}")
            lin = abs(dd[0.5] - (dd[0.0] + dd[1.0]) / 2) / max(abs(dd[1.0] - dd[0.0]), 1.0)
            lines.append(f"# linearity at F = 0.5 ({build}, n = {n}): off the chord by {lin:.3f} of its span")
            a.append(dd[0.0])
            b.append(dd[1.0] - dd[0.0])
            ys.append(y)
        num = sum(bi * (yi - ai) for ai, bi, yi in zip(a, b, ys))
        den = sum(bi * bi for bi in b)
        f = min(1.0, max(0.0, num / den if den else 1.0))
        lines.append(f"F\t{build}\t{f:.4f}\t(unclamped {num / den if den else float('nan'):.4f})")
    Path(out).write_text("\n".join(lines) + "\n")
    print("\n".join(lines))


def queue_scale(klogs, out):
    """Correction 2's K: perf's L3 references a decode (m1, one worker) over the projector's
    records served by L3 or DRAM for the same blocks alone (n3). From m1 only."""
    m1 = {}
    for line in (RESEARCH / "distillate/results/i9-m1-cycles.tsv").read_text().splitlines():
        f = line.split("\t")
        if len(f) > 8 and f[2] == "1":
            m1[(f[0], f[1])] = float(f[3]) * float(f[8])  # us a decode x M refs a second = refs a decode
    lines = ["# correction 2's K (RULE.md): perf LLC references a decode (m1, n = 1) over the projector's n3 (same blocks, alone, warm)",
             "build\ttag\tllc_ref_per_decode\tn3_mean\tK"]
    ks = {}
    for tag in ("059", "0510"):
        n3 = []
        for b in STEP5_BLOCKS[:7]:
            p = subprocess.run([str(PROJ), "latency", "--machine", "i9", "--cores", "1", "--passes", "2", "--only", "front",
                                "--l3-queue", QUEUE["default"], str(Path(klogs) / f"{tag}-{b}.dstl")], capture_output=True, text=True, check=True).stdout
            n3.append(int(re.search(r"per core n3 \[(\d+)\]", p).group(1)))
        for build in ("default", "jcc32"):
            ref = m1[(build, tag)]
            k = ref / (sum(n3) / len(n3))
            ks.setdefault(build, []).append(k)
            lines.append(f"{build}\t{tag}\t{ref:.0f}\t{sum(n3) / len(n3):.0f}\t{k:.3f}")
    for build, v in ks.items():
        lines.append(f"K\t{build}\t{sum(v) / len(v):.3f}")
    Path(out).write_text("\n".join(lines) + "\n")
    print("\n".join(lines))


def load_step5():
    spec = importlib.util.spec_from_file_location("step5", RESEARCH / "distillate/step5.py")
    s5 = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(s5)
    return s5


def step5(klogs, variant, out):
    s5 = load_step5()
    queues = {}

    def price(_klogs, tag, n, cache={}):
        r = kernel_price(klogs, tag, n, variant)
        queues[(tag, n)] = r[5]
        return r[:5]

    s5.price = price
    s5.EXTRA.append(f"(model-calibration variant {variant}: {' '.join(options(variant, QUEUE_IPC_DECODE)[1])}"
                    f"{'; settlement computed' if VARIANTS[variant][0] else ''})")
    with tempfile.TemporaryDirectory() as tmp:
        s5.main(klogs, f"{tmp}/o.tsv")
        text = Path(f"{tmp}/o.tsv").read_text()
    head = [f"# model-calibration rescore.py step5, variant {variant}; scored under RULE.md (committed before this run)"]
    for (tag, n), q in sorted(queues.items()):
        if q:
            head.append(f"# queue {tag}@{n}: {q[0]:.2f} requests in flight, L3 x{q[1]:.4f}")
    Path(out).write_text("\n".join(head) + "\n" + text)
    print(Path(out).read_text())


# ------------------------------------------------------------------ the settled walk (m3)

def walk(dumps, source, variant, out):
    settle, opts = options(variant, WIDTH)
    opts = ["--queue-insns-per-rec", str(WALK_PER_RECORD), *opts] if str(VARIANTS[variant][1]).startswith("queue") else opts
    if settle:
        opts = ["--computed", f"settle={SETTLE_IPB}:{SETTLE_IPC}", *opts]
    blocks = sorted(int(p.stem[5:]) for p in Path(dumps).glob("block*.walk"))
    logdir = Path(dumps) / "dstl"
    logdir.mkdir(exist_ok=True)
    rows = {}

    def one(est, comp, sb, recs):
        if settle:
            rest = est - comp
            ti = (recs * WALK_PER_RECORD - SETTLE_IPB * sb) / WIDTH / GHZ / 1e3
            return max(rest, ti) + comp
        return max(est, recs * WALK_PER_RECORD / WIDTH / GHZ / 1e3)

    meta = {}
    for b in blocks:
        log = logdir / f"b{b}.dstl"
        mfile = logdir / f"b{b}.meta"
        if not log.exists() or not mfile.exists():
            r = subprocess.run([str(DIST), "walk", Path(dumps) / f"block{b}.walk", Path(dumps) / f"block{b}.out", log, source],
                               capture_output=True, text=True, check=True)
            f = r.stdout.split("\t")
            mfile.write_text(f"{f[2]}\t{f[12]}\n")
        m, recs = map(int, mfile.read_text().split())
        meta[b] = (m, recs)
    qs = []
    for g in range(0, len(blocks), 10):
        group = blocks[g:g + 10]
        logs = [logdir / f"b{b}.dstl" for b in group]
        e10, c10, s10, q10, _ = run_latency(logs, len(logs), opts)
        qs.append(q10)
        for i, b in enumerate(group):
            e1, c1, s1, _, _ = run_latency([logs[i]], 1, opts)
            m, recs = meta[b]
            rows[b] = (m, recs, one(e1[0], c1[0] if c1 else 0, s1[0] if s1 else 0, recs),
                       one(e10[i], c10[i] if c10 else 0, s10[i] if s10 else 0, recs), c1[0] if c1 else 0.0)
        print(f"{g + len(group)} of {len(blocks)}", file=sys.stderr)
    lines = [f"# model-calibration rescore.py walk, variant {variant}: projector options {' '.join(opts)}; scored under RULE.md",
             f"# 10-worker groups' L3 queue (requests in flight, latency ratio): {[q for q in qs if q]}",
             "block\tm\trecords\tw1_pred_us\tw10_pred_us\tsettle_us"]
    for b, (m, recs, p1, p10, st) in sorted(rows.items()):
        lines.append(f"{b}\t{m}\t{recs}\t{p1:.1f}\t{p10:.1f}\t{st:.1f}")
    Path(out).write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    cmd, *a = sys.argv[1:]
    {"spill": spill, "step5": step5, "walk": walk, "scale": queue_scale}[cmd](*a)
