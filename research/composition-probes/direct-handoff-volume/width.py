#!/usr/bin/env python3
"""Check two complete archived batches before analyzing paired same-build scaling."""

import argparse
import contextlib
import hashlib
import io
import itertools
import json
import math
from pathlib import Path
import re
from statistics import fmean, median, stdev
import subprocess as sp
import sys
import tarfile
import tempfile

import dispatch
import ledger as l
from stage import ROOT

sys.path.insert(0, str(ROOT / "bench"))
import coop_measure
from release_preflight import paired_ratio_ci, t_crit_95

PIN = "30136eaccde7646a3f9410d0d0eafad3936e3a7b"
BASE = "d9b58c32f7b83c00d20814b2463ab7287ab866e0"
CAND = "44366a1ee860eef95c0ab7f6e1cdb1369f0501dc"
REG = "d500963d58579463a964e2cefed1920ce720c65da89e09bafbc3985c6a6dd76c"
REC = "bench-general-dispatch-x4-i9"
ATTEMPT = REC + "/20261219T175222Z-30136eaccde7"
DIR = "research/composition-probes/general-dispatch-x4-i9/"
F = DIR + "wikidata-x4.concat"
WRAP = DIR + "child.sh"
PLAN_PATH = "bench/cooperative/" + REC + ".json"
CASES = {4: 4, 8: 4, 6: 6, 12: 6, 16: 8, 10: 10, 20: 10}
ROLES = {"baseline": BASE, "candidate": CAND}
N = 16


def sha(data):
    return hashlib.sha256(data).hexdigest()


def sources(scratch):
    for p in [WRAP, F, DIR + "score.py", "bench/coop_measure.py"]:
        assert (ROOT / p).read_bytes() == l.blob(PIN, p)
    assert Path(coop_measure.__file__).resolve() == (ROOT / "bench/coop_measure.py").resolve()
    sp.run(
        [
            "git",
            "diff",
            "--quiet",
            CAND,
            PIN,
            "--",
            "src",
            "Cargo.toml",
            "Cargo.lock",
            "build.rs",
            "rust-toolchain.toml",
            "examples/ab.rs",
        ],
        cwd=ROOT,
        check=True,
    )
    assert l.blob(PIN, F).decode().splitlines() == ["corpora/wikidata.bz2"] * 4
    data = (ROOT / "corpora/wikidata.bz2").read_bytes()
    assert sha(data) == l.DATA[l.W][2] and sha(data * 4) == l.DATA[l.X][2]
    text = l.blob(PIN, WRAP).decode()
    for x in (
        "BASE=" + BASE,
        "MEMBER_SHA=" + l.DATA[l.W][2],
        "llvm-args=-x86-branches-within-32B-boundaries",
        "16) n=8",
        "10 | 20) n=10",
        "4 | 8) n=4",
        "6 | 12) n=6",
        "cores-list",
        'exec taskset -c "$mask" "$exe" child mibz2-whole "$t" "$flat"',
    ):
        assert x in text
    for pin in (PIN, BASE):
        ab = l.blob(pin, "examples/ab.rs").decode()
        j = 0
        for x in (
            '("api_s", span(self.read, self.api))',
            "fn whole(",
            "marks().read = Some(Instant::now());",
            "let out = call(&data)?;",
            "marks().api = Some(Instant::now());",
            "h.update(&out);",
            "cpu_self + cpu_kids - startup - sampler - held_s",
        ):
            j = ab.index(x, j) + len(x)
    par = l.blob(PIN, "src/parallel.rs").decode()
    for x in (
        "pub const DIRECT_FROM_CORES: usize = 8;",
        "t.logical >= 2 * t.phys",
        "threads >= t.phys",
        "threads.min(t.phys)",
    ):
        assert x in par
    assert "let workers = parallel::whole_output_workers_here" in l.blob(PIN, "src/lib.rs").decode()
    assert "pool_workers_here(threads" in l.blob(BASE, "src/lib.rs").decode()
    # Prove the geometric estimate under the earlier source, where a too-large estimate refuses.
    p = "src/placed/contiguous/budget.rs"
    geo = l.blob(PIN, p).decode()
    new = l.blob(l.BASE, p).decode()

    def shape(src):
        a = src.index("let eof =")
        end = src.index("Some(Budget", a)
        return "".join(re.sub(r"//[^\n]*", "", src[a:end]).replace(".min(MAX_OUTPUT)", "").split())

    assert geo.count("capacity.min(MAX_OUTPUT).min(data.len().saturating_mul(24))") == 1
    assert shape(geo) == shape(new)

    def levels(ref):
        data = l.blob(ref, "src/pooled.rs").decode()
        at = data.index("pub(crate) fn header_level")
        return data[at : data.index("\n}", at) + 2]

    assert levels(PIN) == levels(l.BASE)
    old = l.blob(PIN, "src/placed/contiguous.rs").decode()
    assert all(
        x in old
        for x in (
            "MAX_OUTPUT: usize = 1 << 30",
            "MAX_WORKERS: usize = 10",
            "PER_BLOCK: usize = 1 << 20",
        )
    )
    with contextlib.redirect_stdout(io.StringIO()) as log:
        dispatch.read_contract(scratch, dispatch.sources()[0])
    print(log.getvalue(), end="")
    assert "wikidata-x4 initial bytes 962315200 " in log.getvalue()
    assert l.DATA[l.X][1] <= 962_315_200 <= 1 << 30
    print("Source, clocks, four equal members, direct eligibility and one-epoch estimate verified.")


def receive(name):
    r = json.loads(l.blob(l.EVIDENCE, "receipts/" + ATTEMPT + "/" + name + ".json"))
    assert (r["event"], r["attempt"]) == (name, ATTEMPT)
    if name != "ended":
        assert r["registration"] == REG
    if name in ("started", "ended"):
        assert r["recipe"] == REC and r["pin"] == PIN
    else:
        assert r["head"] == PIN
    return r


def archive(rec):
    name = rec["bundle"]
    assert name == rec["run"] + ".tar.gz"
    raw = l.blob(l.EVIDENCE, name)
    assert l.blob(rec["evidence_commit"], name) == raw and len(raw) == rec["size"]
    assert rec["sha256"] == sha(raw) == l.blob(l.EVIDENCE, name + ".sha256").split()[0].decode()
    files = {}
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        for m in tf:
            if m.isfile():
                prefix, key = m.name.split("/", 1)
                assert prefix == Path(rec["run"]).name and key not in files
                files[key] = tf.extractfile(m).read()
    print(rec["run"], sha(raw))
    return files


def records():
    start, end, ev = map(receive, ("started", "ended", "evidence"))
    assert (
        start["started_at"] == end["started_at"] and end["exit"] == 0 and end["outcome"] == "passed"
    )
    assert "i9-10900K" in start["host"] and start["cooperative"]
    assert start["roles"] == ev["roles"] == ROLES
    plan = json.loads(l.blob(PIN, PLAN_PATH))
    assert sha(json.dumps(plan, sort_keys=True).encode()) == REG and plan["roles"] == ROLES
    assert plan["batches"] == start["batches"] == ev["batches"] == 2
    assert plan["rounds_per_batch"] == 8 and plan["measure"]["threads"] == sorted(CASES)
    assert plan["measure"]["files"] == {F: sha(l.blob(PIN, F))}
    assert plan["measure"]["arms"] == [
        a + "@" + WRAP for a in ("cand-default", "master-default", "cand-jcc32", "master-jcc32")
    ]
    batches = []
    prior = None
    for i in range(2):
        key = f"batch-{i:04d}"
        rec = receive(key)
        assert rec["run"] == ATTEMPT + "-" + key and rec["index"] == i and not rec["overran"]
        state = ("partial", "final")[i]
        assert rec["completeness"] == state and rec["effort_seconds"] <= plan["batch_seconds"]
        d = archive(rec)
        if prior is not None:
            for ext in (".json", ".sha256"):
                assert prior["batch-0000" + ext] == d["batch-0000" + ext]
        prior = d
        assert d["toolchain.txt"].startswith(b"rustc 1.99.1 (58cf8f9c3 2026-10-13)")
        assert d["commits.txt"].decode().splitlines() == [
            "head " + PIN,
            "baseline " + BASE,
            "registered-candidate " + CAND,
        ]
        partial = json.loads(d["batch_receipt.json"])
        # submit.sh adds its publication time to the outer receipt only.
        assert (
            b'occupancy = float(b.get("occupancy_seconds") or 0) + max(0.0, time.time() - float(started))'
            in l.blob(PIN, "bench/submit.sh")
        )
        before = partial.pop("occupancy_seconds")
        assert 0 <= before <= rec["occupancy_seconds"]
        assert all(rec[k] == v for k, v in partial.items())
        print(
            "post-active occupancy seconds inside and published", before, rec["occupancy_seconds"]
        )
        assert json.loads(d["completeness.json"])["completeness"] == state
        assert d["outcome.txt"].decode().strip() == rec["outcome"]
        raw = d[key + ".json"]
        assert sha(raw) == d[key + ".sha256"].decode().strip()
        batch = json.loads(raw)
        assert batch["index"] == i and len(batch["samples"]) == 224
        for k in ("active_started_at", "active_ended_at", "effort_seconds"):
            assert batch[k] == rec[k]
        m = batch["machine"]
        assert (
            m["executables"][WRAP] == sha(l.blob(PIN, WRAP))
            and m["files"] == plan["measure"]["files"]
        )
        assert m["affinity"] == list(range(20)) and m["settle"]["settled"]
        e = m["env"]
        assert (
            e["core_cpus"] == [f"{q},{q + 10}" for q in range(10)]
            and e["cores"] == 10
            and e["cpus"] == 20
        )
        assert e["cpu_quota"]["state"] == "unlimited" and e["cpu_quota"]["cpus"] is None
        batches.append(batch)
    for field in ("size", "bundle", "run", "sha256", "outcome", "completeness"):
        assert ev[field] == rec[field]
    assert l.blob(ev["evidence_commit"], ev["bundle"]) == l.blob(l.EVIDENCE, rec["bundle"])
    assert json.loads(d["plan.json"]) == plan and json.loads(d["roles.json"]) == ROLES
    identity = json.loads(d["identity.json"])
    assert identity["registration"] == REG and identity["pin"] == PIN
    assert all(b["identity"] == identity for b in batches)
    rows = coop_measure.verify_grid(plan, batches)
    assert len(rows) == 448
    out = {}
    for r in rows:
        a = r["arm"].split("@")[0]
        k = a, r["threads"], r["round"]
        assert k not in out and r["termination"] == "success" and r["err"] == ""
        assert r["hash"] == l.DATA[l.X][3] and r["file"] == F
        assert r["api_s"] + r["read_s"] + r["verify_s"] <= r["wall"] + 0.000052
        assert all(r[x] > 0 for x in ("api_s", "read_s", "verify_s", "wall", "cpu", "rss_kb"))
        out[k] = r
    print(
        "448 samples. The two complete batches agree on input, output, order, toolchain and registered regime."
    )
    return out


def get(data, role, build, t, start=0, n=16):
    return [data[role + "-" + build, t, i] for i in range(start, start + n)]


def pair(x, y, field="api_s"):
    return paired_ratio_ci([r[field] for r in x], [r[field] for r in y])


def original(data):
    with tempfile.TemporaryDirectory() as d:
        result = Path(d) / "records.jsonl"
        result.write_text("".join(json.dumps(r) + "\n" for r in data.values()))
        score = sp.check_output([sys.executable, "-B", ROOT / DIR / "score.py", result], text=True)
    prior = (ROOT / "frontier/deltas/2026-12-19-cpu-identity-free-dispatch-4.md").read_text()
    values = lambda text: re.findall(r"[0-9]\.\d{4} \[[0-9]\.\d{4}, [0-9]\.\d{4}\]", text)
    raw = values(score)
    assert len(raw) == 14 and raw == values(prior)
    assert score.strip().endswith("VERDICT: MERGE")
    print("All 14 registered child intervals agree with the publication.")
    print("layout request cores child_ratio lo hi base_API_median cand_API_median API_ratio lo hi")
    passed = []
    for i, (build, t) in enumerate(itertools.product(l.BUILDS, CASES)):
        x, y = (get(data, r, build, t) for r in ("cand", "master"))
        wall = pair(x, y, "wall")
        g = pair(x, y)
        med = [median(1e3 * r["api_s"] for r in group) for group in (y, x)]
        old = [float(a) for a in re.findall(r"[0-9]\.\d{4}", raw[i])]
        # The original t(15) table rounded to 2.131 and its score printed four decimals.
        assert all(abs(a - b) < 0.0001 for a, b in zip(wall, old, strict=True))
        if t == 16:
            passed.append(wall[0] < 1 and g[0] <= 0.97)
        print(build, t, CASES[t], *(f"{v:.6f}" for v in (*wall, *med, *g)))
    print("switch at 16 points at least 3pct lower API", passed)


def measures(group, t):
    n = CASES[t]
    assert t in (16, 10, 20) and n in (8, 10)
    for r in group:
        a, w, q = [r[k] * 1e3 for k in ("api_s", "wall", "cpu")]
        p = q - w + a
        h = a - p / n
        yield a, w, q, p, h


def ci(values):
    m = fmean(values)
    half = t_crit_95(len(values) - 1) * stdev(values) / math.sqrt(len(values))
    return m, m - half, m + half


def fitted(data):
    results = []
    for build in l.BUILDS:
        for offset, n in ((0, 16), (0, 8), (8, 8)):
            batch = "both" if n == 16 else str(offset // 8)
            groups = {t: get(data, "cand", build, t, offset, n) for t in (16, 10, 20)}
            cols = {t: list(zip(*measures(g, t), strict=True)) for t, g in groups.items()}
            for t, (a, w, q, p, h) in cols.items():
                if n == 16:
                    lo, hi = (145, 175) if t != 16 else (170, 210)
                    results.append((build, t, "API_median_in_band", lo <= median(a) <= hi))
                    results.append((build, t, "median_H_0_to_10", 0 <= median(h) < 10))
                l.fmt(
                    "candidate",
                    build,
                    batch,
                    t,
                    CASES[t],
                    median(a),
                    fmean(a),
                    fmean(w),
                    fmean(q),
                    fmean(p),
                    median(h),
                    fmean(h),
                    sum(v < 0 for v in h),
                )
            for x, y in [(16, 10), (16, 20), (20, 10)]:
                g = pair(groups[x], groups[y])
                print("ratio", build, batch, f"{x}/{y}", *(f"{v:.6f}" for v in g))
                if n == 16:
                    yes = 1.15 <= g[0] <= 1.25 if x == 16 else abs(g[0] - 1) <= 0.02
                    results.append((build, f"{x}/{y}", "ratio", yes))
            for control in (10, 20):
                a8, w8, q8, p8, h8 = cols[16]
                a10, w10, q10, p10, h10 = cols[control]

                def difference(x, y, scale=1.0):
                    return [a - scale * b for a, b in zip(x, y, strict=True)]

                delta = difference(a10, a8, 0.8)
                service = [z / 10 for z in difference(p10, p8)]
                hole = difference(h10, h8, 0.8)
                for d, c, h in zip(delta, service, hole, strict=True):
                    assert abs(d - c - h) < 1e-9
                # Each CPU read ±.054 ms inclusive of rusage, W ±.05 and API ±.0005.
                # For two readings at n=10 the adverse additional 10 ms each costs 2 ms.
                full = 2 * (10 + 0.054 + 0.05 + 0.0005) / 10
                margin = ci(service)[1] - full
                pc = 100 * (fmean(p10) / fmean(p8) - 1)
                vals = [*ci(delta), *ci(service), *ci(hole), margin, pc, fmean(difference(q10, q8))]
                print("scale", build, batch, control, *(f"{v:.6f}" for v in vals))
                if n == 16:
                    for key, flag in (
                        ("P_change_1_to_7", 1 <= pc <= 7),
                        ("delta_positive", fmean(delta) > 0),
                        ("service_gt_H", fmean(service) > fmean(hole)),
                    ):
                        results.append((build, control, key, flag))
                yield build, control, batch, margin > 0, fmean(service) > 0
    for build, tag, key, yes in results:
        if not yes:
            print("forecast miss", build, tag, key)
    print("width forecasts", sum(y[-1] for y in results), "/", len(results))


def account(data):
    print(
        "candidate layout batch request N median_T mean_T mean_W mean_Q mean_P median_H mean_H negative_H_n"
    )
    print("ratio layout batch requests point lo hi")
    print(
        "scale layout batch ten_request T10-.8T8 lo hi dP/10 lo hi H10-.8H8 lo hi service_lower_extra dP_pct raw_dQ"
    )
    rows = list(fitted(data))
    assert len(rows) == 12
    tests = [ok for _, _, batch, ok, sign in rows if batch == "both"]
    batches = [sign for _, _, batch, ok, sign in rows if batch != "both"]
    neg = sum(
        1
        for build in l.BUILDS
        for t in [10, 16, 20]
        for *_, h in measures(get(data, "cand", build, t), t)
        if h < 0
    )
    print(
        "negative H records",
        neg,
        "robust pooled service endpoints",
        sum(tests),
        "/4 positive batches",
        sum(batches),
        "/8",
    )
    print("supported increase in proxy work", neg == 0 and all(tests) and all(batches))


if __name__ == "__main__":
    assert __debug__
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("scratch", type=Path)
    sources(p.parse_args().scratch)
    rows = records()
    original(rows)
    account(rows)
