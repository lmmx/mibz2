#!/usr/bin/env python3
"""bench-stream-source-pool-i9: `i9.py run OUT INPUTS BIN_default BIN_jcc32`, `i9.py score OUT`,
`i9.py inputs DIR CUT CHUNKS...`. The cells, the rule and the predictions are README.md's
"i9 registration"; nothing here is fitted to data."""
import bz2, glob, hashlib, json, math, os, random, subprocess, sys, time
from pathlib import Path

ROUNDS = int(os.environ.get("ROUNDS", "12"))
SETTLE = float(os.environ.get("SETTLE", "2"))
T975 = {3: 3.182, 5: 2.571, 7: 2.365, 9: 2.262, 11: 2.201, 14: 2.145}
PRIMARY = ["wikidata-x4", "distinct-1200"]
GUARDS = ["text-x8", "random", "zeros", "pattern"]
# (build, placement, threads, inputs, arms): pinned = that many cores, one CPU each
CELLS = (
    [(b, "all", 10, PRIMARY, ["serial", "pool", "mem"]) for b in ("default", "jcc32")]
    + [("default", p, t, PRIMARY, ["serial", "pool"])
       for p, t in (("pinned", 10), ("all", 8), ("pinned", 6), ("all", 4), ("pinned", 4))]
    + [("default", p, t, GUARDS, ["serial", "pool"]) for p, t in (("all", 10), ("pinned", 6))]
)


def cores():
    """One CPU of each physical core this process may use, in order"""
    allowed, seen, out = os.sched_getaffinity(0), set(), []
    for c in sorted(allowed):
        top = Path(f"/sys/devices/system/cpu/cpu{c}/topology")
        key = tuple((top / n).read_text().strip() for n in ("physical_package_id", "core_id"))
        if key not in seen:
            seen.add(key)
            out.append(c)
    return out


def decode(exe, arm, path, threads, cpus=None, check=False):
    p = subprocess.run([exe, arm, path, str(threads)] + ["check"] * check, capture_output=True,
                       text=True, preexec_fn=(lambda: os.sched_setaffinity(0, cpus)) if cpus else None)
    if p.returncode:
        raise SystemExit(f"{arm} {path}: exit {p.returncode}: {p.stderr[-800:]}")
    f = p.stdout.rstrip("\n").split("\t")
    return {"wall": float(f[2]), "cpu": float(f[3]), "rss": int(f[4]), "bytes": int(f[5]), "crc": f[6],
            "note": f[7] if len(f) > 7 else ""}


def run(out, inputs, bins):
    one = cores()
    path = lambda n: str(inputs / f"{n}.bz2")
    refs = {}
    with (out / "exact.jsonl").open("w") as o:
        for n in PRIMARY + GUARDS:
            for b, exe in bins.items():
                for arm in ("serial", "pool", "mem"):
                    r = decode(exe, arm, path(n), 10, check=True)
                    print(json.dumps({"input": n, "build": b, "arm": arm, **r}), file=o)
                    ref = refs.setdefault(n, (r["bytes"], r["crc"]))
                    if ref != (r["bytes"], r["crc"]):
                        raise SystemExit(f"{n} {b} {arm}: output differs")
                    if arm == "pool" and "repaired: 0," not in r["note"]:
                        raise SystemExit(f"{n}: the pool did not decode every block: {r['note']}")
    with (out / "rows.jsonl").open("w") as o:
        for build, place, t, names, arms in CELLS:
            if place == "pinned" and len(one) < t:
                raise SystemExit(f"pinned {t} needs {t} cores, have {len(one)}")
            cpus = set(one[:t]) if place == "pinned" else None
            for n in names:
                for i in range(-1, ROUNDS):  # (round -1 is a warm-up, dropped)
                    k = i % len(arms)
                    order = arms[k:] + arms[:k]
                    for arm in order if i // len(arms) % 2 == 0 else order[::-1]:
                        time.sleep(SETTLE)
                        r = decode(bins[build], arm, path(n), t, cpus)
                        if r["bytes"] != refs[n][0]:
                            raise SystemExit(f"{n} {arm}: {r['bytes']} bytes")
                        if i >= 0:
                            print(json.dumps({"build": build, "place": place, "threads": t, "input": n,
                                              "round": i, "arm": arm, **r}), file=o, flush=True)


def ratio(a, b):
    d = [math.log(x / y) for x, y in zip(a, b)]
    mu = sum(d) / len(d)
    h = T975[len(d) - 1] * math.sqrt(sum((v - mu) ** 2 for v in d) / (len(d) - 1) / len(d))
    return [math.exp(v) for v in (mu, mu - h, mu + h)]


def verdict(cells):
    """`cells[(build, place, threads, input)]` = pool/serial wall [ratio, low, high]"""
    ok = all(cells[b, "all", 10, n][2] <= 0.90 for b in ("default", "jcc32") for n in PRIMARY)
    guard = [n for n in GUARDS if cells["default", "all", 10, n][1] > 1.05]
    if not ok:
        return "STOP" if any(cells["default", "all", 10, n][2] > 1 for n in PRIMARY) else "PARTIAL"
    return "GUARD " + ",".join(guard) if guard else "KEEP"


def score(out):
    rows = [json.loads(l) for l in (out / "rows.jsonl").open()]
    text, cells = [], {}
    for build, place, t, names, arms in CELLS:
        for n in names:
            got = {a: sorted((r for r in rows if (r["build"], r["place"], r["threads"], r["input"], r["arm"])
                              == (build, place, t, n, a)), key=lambda r: r["round"]) for a in arms}
            if any([r["round"] for r in g] != list(range(ROUNDS)) for g in got.values()):
                raise SystemExit(f"incomplete cell {build} {place} {t} {n}")
            for base in arms:
                if base == "pool":
                    continue
                rs = {m: ratio([max(r[m], 1e-2 if m == "cpu" else 0) for r in got["pool"]],
                               [max(r[m], 1e-2 if m == "cpu" else 0) for r in got[base]]) for m in ("wall", "cpu", "rss")}
                if base == "serial":
                    cells[build, place, t, n] = rs["wall"]
                med = {a: sorted(r["wall"] for r in got[a])[ROUNDS // 2] for a in ("pool", base)}
                gbs = got["pool"][0]["bytes"] / med["pool"] / 1e9
                text.append(f"{build:7} {place:6} {t:2} {n:13} pool/{base:6} " + "  ".join(
                    f"{m} {v[0]:.3f} [{v[1]:.3f}, {v[2]:.3f}]" for m, v in rs.items())
                    + f"  {med['pool']*1e3:.1f} vs {med[base]*1e3:.1f} ms, {gbs:.2f} GB/s")
    text.append("VERDICT " + verdict(cells))
    (out / "summary.txt").write_text("\n".join(text) + "\n")
    (out / "outcome.txt").write_text(text[-1] + "\n")
    print("\n".join(text))


def inputs(d, cut, chunks):
    d.mkdir(parents=True, exist_ok=True)
    put = lambda n, b: (d / f"{n}.bz2").write_bytes(b)
    put("wikidata-x4", Path("corpora/wikidata.bz2").read_bytes() * 4)
    pre = d / "prefix.bin"
    pre.write_bytes(b"".join(Path(c).read_bytes() for c in chunks))
    subprocess.run([cut, pre, d / "distinct-1200.bz2", "1200"], check=True, stdout=2)
    pre.unlink()
    # (tracked files, so the pin fixes these bytes; their hash is in the bundle)
    prose = b"".join(Path(f).read_bytes() for f in sorted(glob.glob("docs/journal/*.md")))
    put("text-x8", bz2.compress(prose[:8_000_000]) * 8)
    put("random", bz2.compress(random.Random(0).randbytes(60_000_000)))
    put("zeros", bz2.compress(bytes(400_000_000)))
    put("pattern", bz2.compress(bytes(range(251)) * 400_000))
    want = {"wikidata-x4": "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e",
            "distinct-1200": DISTINCT}
    for n in PRIMARY + GUARDS:
        h = hashlib.sha256((d / f"{n}.bz2").read_bytes()).hexdigest()
        print(h, n)
        if want.get(n, h) != h:
            raise SystemExit(f"{n}: not the pinned input")


DISTINCT = "7a5e6d1c2143485d3de8810d039f4a227cbb5828b423bb8731f38f4fe0427ba2"

if __name__ == "__main__":
    if sys.argv[1] == "run":
        run(Path(sys.argv[2]), Path(sys.argv[3]), {"default": sys.argv[4], "jcc32": sys.argv[5]})
    elif sys.argv[1] == "score":
        score(Path(sys.argv[2]))
    else:
        inputs(Path(sys.argv[2]), sys.argv[3], sys.argv[4:])
