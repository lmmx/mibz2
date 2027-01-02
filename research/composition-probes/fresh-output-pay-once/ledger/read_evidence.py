"""Reads the i9 bundles the ledger cites and prints the figures. No third-party imports.

    python3 -I ledger/read_evidence.py --fetch DIR   # copy bundles from origin/evidence, check SHA-256, unpack
    python3 -I ledger/read_evidence.py DIR > data/i9-observations.json
"""
import collections, glob, hashlib, json, os, statistics as st, subprocess, sys, tarfile

BUNDLES = {
    "first-touch": "contended-first-touch/run-20261223T164557Z",
    "decode-into": "decode-into-r5/run-20261223T145116Z",
    "output-reuse": "output-reuse/run-20261222T210833Z",
    "front-ranks": "front-ranks-adopt/run-20261225T004239Z",
    "prefault-128k": "direct-prefault-128k-i9/run-20261222T203020Z",
    "stage-counters": "stage-counters-i9/run-20261219T092751Z",
}


def fetch(d):
    for k, p in BUNDLES.items():
        blob = subprocess.run(["git", "show", f"origin/evidence:{p}.tar.gz"], capture_output=True, check=True).stdout
        side = subprocess.run(["git", "show", f"origin/evidence:{p}.tar.gz.sha256"], capture_output=True, check=True)
        want, got = side.stdout.split()[0].decode(), hashlib.sha256(blob).hexdigest()
        assert want == got, (p, want, got)
        os.makedirs(f"{d}/{k}", exist_ok=False)
        open(f"{d}/{k}.tgz", "wb").write(blob)
        tarfile.open(f"{d}/{k}.tgz").extractall(f"{d}/{k}", filter="data")
        print("ok", got, p)


def rows(d, k, name):
    f, = glob.glob(f"{d}/{k}/**/{name}", recursive=True)
    return [json.loads(l) for l in open(f)]


med = lambda v: round(st.median(v), 4) if v else None


def main(d):
    out = {}
    # First touch: cycles per page by privilege, DRAM MiB, wall.
    cells = collections.defaultdict(lambda: collections.defaultdict(list))
    for r in rows(d, "first-touch", "counts.jsonl"):
        if r.get("meta"):
            continue
        c, res = cells[r["cell"]], r["result"]
        if r["phase"] == "time":
            for f in ("wall_us", "ut_us", "st_us", "minflt", "free_us", "worker_ut_us", "worker_st_us"):
                if f in res and res[f] is not None:
                    c[f].append(res[f])
        for e, v in r.get("counts", {}).items():
            c[e].append(v)
    out["first_touch"] = {k: {e: med(v) for e, v in c.items()} for k, c in sorted(cells.items())}
    # Calls that keep their output against calls that do not.
    for key in ("decode-into", "output-reuse"):
        acc = collections.defaultdict(lambda: collections.defaultdict(list))
        for r in rows(d, key, "default.jsonl"):
            cell = r.get("cell") or "?"
            for c in r["calls"]:
                a = acc[f"{cell}|{r['arm']}|w{r['workers']}|{'first' if c['lap'] == 0 else 'later'}"]
                for f in ("call_ms", "free_ms", "user_ms", "sys_ms", "minflt"):
                    a[f].append(c[f])
        out[key] = {k: {**{f: med(v) for f, v in a.items()}, "n": len(a["call_ms"])} for k, a in sorted(acc.items())}
    acc = collections.defaultdict(lambda: collections.defaultdict(list))
    for r in rows(d, "front-ranks", "runs-default-10.jsonl"):
        a = acc[r["corpus"] + "|" + ("ranks" if "default-ranks" in r["arm"] else "base")]
        for f in ("api_s", "cpu", "read_s", "wall"):
            a[f].append(r[f])
    out["front-ranks"] = {k: {**{f: med(v) for f, v in a.items()}, "n": len(a["api_s"])} for k, a in sorted(acc.items())}
    acc = collections.defaultdict(lambda: collections.defaultdict(list))
    for r in rows(d, "prefault-128k", "counters-default.jsonl"):
        if r.get("kind") == "sample":
            a = acc[r["corpus"] + "|" + r["arm"]]
            a["api_s"].append(r["api_s"])
            for e, v in r["counts"].items():
                a[e].append(v)
    out["prefault-128k"] = {k: {f: med(v) for f, v in a.items()} for k, a in sorted(acc.items())}
    out["bundles"] = {k: {"path": p, "sha256": hashlib.sha256(open(f"{d}/{k}.tgz", "rb").read()).hexdigest()} for k, p in BUNDLES.items()}
    json.dump(out, sys.stdout, indent=1)
    print()


if __name__ == "__main__":
    fetch(sys.argv[2]) if sys.argv[1] == "--fetch" else main(sys.argv[1])
