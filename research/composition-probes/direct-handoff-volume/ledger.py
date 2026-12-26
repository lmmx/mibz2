#!/usr/bin/env python3
"""Rebuild the evidence tables from git objects. Run from the repository root."""
import hashlib
import io
import itertools
import json
import subprocess
import tarfile
from collections import Counter
from statistics import mean, median

if not __debug__:
    raise SystemExit("Do not disable assertion checks")

EVIDENCE = "0385c33d1610f0459c60fb91d8ffc97df86bbdc6"
BASE = "935239c7f9eabd1a01b87fd8a29988d78bde0fb6"
W, X = "wikidata", "wikidata-x4"
DATA = {
    W: (11854933, 209700196, "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915",
        "a8830caee5c511a6", "ba5c3c18a4097efc"),
    X: (47419732, 838800784, "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e",
        "0bb184f44d120804", "48c6ac30557a2f1c"),
}
V38 = "d89d109f5d5f2458df3f8b4fb45db764ed0a9d83"
SHA_OUTPUT = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
V33 = "3271d52f660922c0d5d08856b407fa67e069f665"
V35 = "de62367f42d7912b58bc93cbffe32e556aa2a11a"
LOW = "db20935fbd58a85f7134feb48366f389027abe8d"
RELEASE = "004d9c30673c9481c5c61aa607afa5068c3df702"
BUILDS = ["default", "jcc32"]


def blob(ref, path):
    return subprocess.check_output(["git", "show", f"{ref}:{path}"])


def bundle(job, date, pin):
    recipe = "bench-" + job
    attempt = f"{recipe}/{date}Z-{pin[:12]}"

    def receipt(kind):
        r = json.loads(blob(EVIDENCE, f"receipts/{attempt}/{kind}.json"))
        assert (r["attempt"], r["event"]) == (attempt, kind)
        if kind != "evidence":
            assert r["pin"] == pin and r["recipe"] == recipe
        return r

    start, evidence, end = map(receipt, ["started", "evidence", "ended"])
    assert end["exit"] == 0 and start["started_at"] == end["started_at"]
    assert "i9-10900K" in start["host"]
    path = evidence["bundle"]
    raw = blob(EVIDENCE, path)
    assert raw == blob(evidence["evidence_commit"], path)
    assert len(raw) == evidence["size"]
    sha = hashlib.sha256(raw).hexdigest()
    assert sha == evidence["sha256"] == blob(EVIDENCE, path + ".sha256").split()[0].decode()
    files = {}
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        for item in tf:
            if item.isfile():
                key = item.name.split("/", 1)[1]
                assert key not in files
                files[key] = tf.extractfile(item).read()
    assert files["commit.txt"].decode().strip() == pin
    print("\n#", attempt, "pin", pin, "sha256", sha)
    return files


def rows(d, key="rows.jsonl"):
    return list(map(json.loads, d[key].splitlines()))


def fmt(*args):
    print(*(f"{x:.4f}" if isinstance(x, float) else x for x in args))


def summary(label, samples, stat=median):
    samples = list(samples)
    result = [stat(vs) for vs in zip(*samples, strict=True)]
    fmt(label, len(samples), *result)
    return result


def check_grid(records, n, field="round"):
    assert sorted(r[field] for r in records) == list(range(n))


def release(x4):
    name = "release-decode-parallel" + ("-x4" if x4 else "")
    d = bundle(name, "20261225T233119" if x4 else "20261225T225916", RELEASE)
    meta = json.loads(d["recorded/meta.json"])
    assert (meta["cpus"], meta["cores"]) == (20, 10)
    assert meta["ref"] == "mibz2-whole" and meta["arms"][meta["ref"]] == "0.5.38"
    assert sorted(meta["arms"].values()) == ["0.5.37", "0.5.38"]
    files = [W, X] if x4 else [W]
    threads = [10, 20] if x4 else [1, 2, 4, 8, 10, 12, 16, 20]
    rounds = 12 if x4 else 10
    rr = rows(d, "runs.jsonl")
    assert len(rr) == rounds * 2 * len(files) * len(threads)
    print("release medians, ms. version corpus threads n API wall CPU read verify rest "
          "runq P P/T (10T-P)/10 min-P/T max-P/T n>10")
    calls = {}
    for f, t, arm in itertools.product(files, threads, sorted(meta["arms"])):
        a, b, digest, h, _ = DATA[f]
        assert meta["files"][f] == {"bytes": a, "sha256": digest}
        cell = [r for r in rr if (r["corpus"], r["threads"], r["arm"]) == (f, t, arm)]
        check_grid(cell, rounds)
        cpus = ",".join(map(str, range(20 if x4 else t)))
        if not x4 and (t == 1 or t > 10):
            cpus = "1" if t == 1 else "all"
        v = []
        for r in cell:
            assert r["termination"] == "success" and r["parallel"] and not r["err"]
            assert (r["out"], r["hash"], r["cpus"]) == (b, h, cpus)
            T, wall, cpu, read, verify, runq = [
                r[k] * 1000 for k in ("api_s", "wall", "cpu", "read_s", "verify_s", "runq_s")
            ]
            P = cpu - (wall - T)
            direct = x4 or t > 10
            v.append((T, wall, cpu, read, verify, wall - T - read - verify, runq,
                      P, P/T, T - P/10 if direct else float("nan")))
        label = f"{meta['arms'][arm]} {f} {t}"
        places = [row[8] for row in v]
        fmt(label, len(v), *map(median, zip(*v)), min(places), max(places),
            sum(z > 10 for z in places) if direct else "-")
        if x4 and arm == meta["ref"]:
            calls[f, t] = v
    if x4:
        print("release 0.5.38 means as above without extrema")
        for key, v in calls.items():
            summary(" ".join(map(str, key)), v, mean)
        print("release 0.5.38 descriptive contrasts of medians")
        for t in threads:
            t1, t4 = [median(row[0] for row in calls[f, t]) for f in files]
            fmt("req", t, "T4/T1", t4/t1, "intercept", (4*t1-t4)/3, "increment", (t4-t1)/3)
        t10, t20 = [median(row[0] for row in calls[X, t]) for t in threads]
        target = DATA[X][1] / 1e7
        fmt("20/10", t20/t10, "T10", t10, "GB/s", DATA[X][1]/1e6/t10,
            "ms to remove", t10-target, "%", 100*(1-target/t10), "work-ms", 10*(t10-target))
        print("individual 0.5.38 x4 10 (ms as above)")
        for row in calls[X, 10]:
            fmt(*row)

def stages():
    d = bundle("stage-counters-i9", "20261219T092746",
               "3c8918fa25d4f3e292e9a5483a77f58c06188464")
    assert d["decoder-pin.txt"].decode().strip() == V33
    assert DATA[X][2] in d["corpus.sha256"].decode()
    assert SHA_OUTPUT == d["decoded-ref.sha256"].split()[0].decode()
    print("elapsed ms, T B M O X G G/N main-M main-O main-unbracketed")
    for b, mode in itertools.product(BUILDS, ["10t_direct", "1t"]):
        n = 10 if mode == "10t_direct" else 1
        first, later, parts = [], [], []
        for name in ("core", "td_l1a", "td_l1b"):
            rr = rows(d, f"stage_counters/{b}-{mode}-{name}.jsonl")
            check_grid(rr, 7, "rep")
            for r in rr:
                assert (r["in_bytes"], r["out_bytes"]) == DATA[X][:2]
                assert r["mode"] == mode and r["sha256"] == (None if r["rep"] else SHA_OUTPUT)
                perf = r["perf"]
                assert not perf["errors"] and perf["pass"] == name
                roles = perf["roles"]
                assert roles["main"]["threads"] == 1
                assert sum(g["threads"] for g in roles.values()) == 1 + 2*(n-1)
                s = Counter()
                for g in roles.values():
                    s.update({k: v["ns"]/1e6 for k, v in g["stages"].items()})
                main = {k: v["ns"]/1e6 for k, v in roles["main"]["stages"].items()}
                M, O = s.pop("magic_scan"), s.pop("other_overhead")
                T, B = 1000*r["wall_s"], sum(s.values())
                G = n*T - B
                z = (T, B, M, O, G-M-O, G, G/n, main["magic_scan"],
                     main["other_overhead"], T-sum(main.values()))
                if r["rep"] == 0:
                    first.append(z)
                    parts.append(s)
                    fmt(b, mode, name, 0, *z)
                else:
                    later.append(z)
        print("summary n and columns above")
        summary(f"{b} {mode} first-mean", first, mean)
        summary(f"{b} {mode} first-median", first)
        summary(f"{b} {mode} drop-mean", later, mean)
        summary(f"{b} {mode} drop-median", later)
        print("B mean ms by stage, first only", *(f"{k}={mean(p[k] for p in parts):.3f}" for k in parts[0]))


def check_calls(rr, n, f):
    check_grid(rr, n)
    for r in rr:
        for c in r["calls"]:
            assert (c["out"], c["hash"]) == (DATA[f][1], DATA[f][4])
            assert not c.get("refused", False)
        assert r["calls"][0]["lap"] == 0


def usage(c, direct=True):
    t, u, s = (c[k] for k in ("call_ms", "user_ms", "sys_ms"))
    return t, u, s, c["minflt"], c["free_ms"], (u+s)/t, t-(u+s)/10 if direct else float("nan")


def reuse():
    d = bundle("output-reuse-i9", "20261222T210751",
               "67c0573e918e6b98808284652fa7c007f0f2f3f9")
    assert d["pin.txt"].decode().strip() == V35 and DATA[X][2] in d["inputs.sha256"].decode()
    print("x4 lap 0, n T U S minflt free (U+S)/T unused/10 proxy-error-per-call-ms less-nominal-warmup")
    data = rows(d)
    for b, a in itertools.product(BUILDS, ["api", "0", "S"]):
        rr = [r for r in data if (r["cell"], r["build"], r["arm"]) == (X, b, a)]
        check_calls(rr, 12 if b == "default" else 8, X)
        vs = []
        for r in rr:
            cc = r["calls"]
            assert (r["workers"], r["forced"], len(cc)) == (10, None, 6)
            assert cc[0]["used"] == (0 if a == "api" else 10)
            error = r["cpu_ms"] - r["wall_ms"] + sum(
                c["call_ms"]-c["sys_ms"]-c["user_ms"] for c in cc)
            # r3/probe.rs spins ten threads for 100 ms. ab has a separate parent.
            vs.append((*usage(cc[0]), error/len(cc), (error - 9*100)/len(cc)))
        summary(f"{b} {a} median", vs)
        summary(f"{b} {a} mean", vs, mean)


def low():
    d = bundle("decode-parallel-low-thread-i9", "20261224T095802",
               "60cb1b75fe68255f605a67f841d1ea45b03bdf99")
    assert d["base.txt"].decode().strip() == LOW
    assert all(DATA[f][2] in d["inputs.sha256"].decode() for f in (W, X))
    print("shipped lap 0 medians, n T U S minflt free (U+S)/T unused/10")
    data = rows(d)
    for b, (f, p) in itertools.product(BUILDS, [(W, "p1"), (W, "u1"), (X, "u8"),
                                                (X, "p10"), (X, "u10")]):
        rr = [r for r in data if (r["cell"], r["build"], r["arm"], r["placement"])
              == (f, b, "shipped", p)]
        check_calls(rr, 12, f)
        route = "direct" if p == "u10" else "stream"
        assert all(r["calls"][0]["route"] == route for r in rr)
        summary(f"{b} {f} {p} {route}", [usage(r["calls"][0], route == "direct") for r in rr])

def touch():
    d = bundle("contended-first-touch-i9", "20261223T164552",
               "4ec4a8a9d54f55b70a46588425b4cca259a730f9")
    assert d["pin.txt"].decode().strip() == V35 and DATA[W][2] in d["inputs.sha256"].decode()
    meta, *rr = rows(d, "counts.jsonl")
    assert meta["meta"] and len(rr) == 836

    def group(name, phase="time", key=None):
        g = [r for r in rr if r["cell"] == name and r["phase"] == phase and
             (key is None or key == r["group"])]
        check_grid(g, 7 if phase == "time" else 3, "rep")
        for r in g:
            z = r["result"]
            assert not z["majflt"]
            if name.startswith("insitu"):
                assert z["len"] == DATA[X][1]
            if phase != "time":
                assert all(v == 100 for v in r["enabled"].values())
        return g

    print("in-call usage n T U S minflt free (U+S)/T unused/10")
    for n in (10, 8):
        name = f"insitu-{n}"
        g = group(name)
        vs = []
        for r in g:
            z = r["result"]
            t, u, s, fr = [z[k]/1000 for k in ("call_us", "ut_us", "st_us", "free_us")]
            vs.append((t, u, s, z["minflt"], fr, (u+s)/t, t-(u+s)/10 if n == 10 else float("nan")))
        summary(name + " median", vs)
        summary(name + " mean", vs, mean)
        print("independent median counter groups per call")
        for key in ["priv", "rfo", "llc", "tlb", "stall", None]:
            g = group(name, "count" if key else "imc", key)
            fmt(name, key or "imc-MiB", *(
                f"{k}={median(r['counts'][k] for r in g):.3f}" for k in g[0]["counts"]))
    print("shared-mapping micro medians per condition, ms. pace workers pages n T U S "
          "minflt spin-ms aggregate")
    for pace, w in itertools.product([0, 4500], [1, 2, 4, 6, 8, 10]):
        results = []
        for kind in ("fresh", "populated"):
            name = f"micro-w{w}-shared-{kind}-p{pace}"
            z = [r["result"] for r in group(name)]
            assert all((c["bytes"], c["map_pages"], c["segments"]) ==
                       (838765216, 204777, 932) for c in z)
            v = [(c["wall_us"]/1000, c["ut_us"]/1000, c["st_us"]/1000, c["minflt"],
                  c["spin_us"]/1000) for c in z]
            results.append(summary(f"{pace} {w} {kind}", v))
        fmt("fresh minus populated T S", *(results[0][i]-results[1][i] for i in (0, 2)))


if __name__ == "__main__":
    print("repo base", BASE, "evidence", EVIDENCE)
    subprocess.run(["git", "diff", "--exit-code", "--quiet", BASE, V38, "--",
                    "src", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "examples/ab.rs"], check=True)
    release(True)
    release(False)
    stages()
    reuse()
    low()
    touch()
