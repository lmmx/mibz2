#!/usr/bin/env python3
"""Check and judge bench-direct-prefault-r2-i9 (rule: README.md, frozen before i9 data).

score.py judge DEFAULT.jsonl JCC32.jsonl    the i9 run
score.py smoke RUNS.jsonl                   a dry run: bytes, route and switch only
"""

import json
import statistics
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "bench"))
import primary_tradeoff  # noqa: E402
from release_preflight import paired_ratio_ci  # noqa: E402

PLAIN, ASK = "direct-plain", "direct-provision"
THREADS, ROUNDS = 10, 16
X4, DISTINCT = "wikidata-x4", "wikidata-distinct-1200"
# corpus: (output hash, output bytes, whether its reservation reaches the 16 MiB threshold)
KNOWN = {
    X4: ("0bb184f44d120804", 838_800_784, True),
    DISTINCT: ("4a44f05c9ad89fd6", 853_199_974, True),
    "text-x8": ("826eacf18008d332", 63_501_400, True),
    "text": ("fc777964fd9417b8", 7_937_675, False),
    "random": ("bb2c86aa2b3fdab2", 2_000_000, False),
}
ORDER = list(KNOWN)


class Void(Exception):
    pass


def need(ok, why):
    if not ok:
        raise Void(why)


def load(path):
    return [json.loads(x) for x in Path(path).read_text().splitlines() if x.strip()]


def check(r, forced):
    name = f"{r.get('corpus')} {r.get('arm')} round {r.get('round')}"
    need(r.get("corpus") in KNOWN and r.get("arm") in (PLAIN, ASK), f"unexpected row {name}")
    need(not r.get("error") and r.get("termination", "success") == "success", f"failed: {name}")
    digest, size, big = KNOWN[r["corpus"]]
    need(r.get("hash") == digest and r.get("out") == size, f"wrong bytes: {name}")
    need(r.get("used_direct") is True, f"not the direct route: {name}")
    need(r.get("forced_workers") == forced, f"forced workers {r.get('forced_workers')}: {name}")
    need(r.get("asked") is (r["arm"] == ASK), f"switch does not match the arm: {name}")
    need(r.get("provision_failed") == 0, f"madvise errno {r.get('provision_errno')}: {name}")
    share = r.get("provision_bytes", -1) / size
    if r["arm"] == ASK and big:
        need(share > 0.98, f"only {share:.1%} of the output requested in batches: {name}")
    else:
        need(share == 0, f"pages requested in an arm or size that should not: {name}")
    need(r.get("thp") not in (None, "unknown"), f"no huge-page policy: {name}")
    for k in ("api_s", "wall", "cpu", "rss_kb"):
        need(isinstance(r.get(k), (int, float)) and r[k] > 0, f"no {k}: {name}")


def cells(rows, corpora):
    by = defaultdict(dict)
    for r in rows:
        check(r, None)
        need(r["threads"] == THREADS, f"{r['threads']} threads")
        key = (r["round"], r["arm"])
        need(key not in by[r["corpus"]], f"repeated cell {r['corpus']} {key}")
        by[r["corpus"]][key] = r
    need(set(by) == set(corpora), f"corpora {sorted(by)}")
    out = {}
    for c in corpora:
        got = by[c]
        need(set(got) == {(i, a) for i in range(ROUNDS) for a in (PLAIN, ASK)}, f"incomplete {c}")
        a = [got[i, PLAIN] for i in range(ROUNDS)]
        b = [got[i, ASK] for i in range(ROUNDS)]
        cell = {"rss_peak_ratio": max(r["rss_kb"] for r in b) / max(r["rss_kb"] for r in a)}
        for k in ("api_s", "wall", "cpu"):
            cell[k] = paired_ratio_ci([r[k] for r in b], [r[k] for r in a])
        for k in ("api_s", "wall", "cpu", "rss_kb", "call_user_s", "call_sys_s", "call_minflt"):
            cell[k + "_med"] = [statistics.median(r[k] for r in v) for v in (a, b)]
        cell["huge_kib"] = [statistics.median(r["anon_huge_kib"] or 0 for r in v) for v in (a, b)]
        out[c] = cell
    return out


def verdict(d):
    """(class, reasons) from the default build's cells: README's rule 1 to 4."""
    x4, dis = d[X4], d[DISTINCT]
    if x4["api_s"][1] > 1 or dis["api_s"][1] > 1:
        return "SLOWER", ["a Wikidata cell's call time is worse beyond noise"]
    if x4["api_s"][2] >= 1:
        return "NOT ESTABLISHED", ["Wikidata x4 call time: the interval reaches 1"]
    why = []
    if dis["api_s"][2] >= 1:
        why.append("distinct blocks do not confirm the call-time gain")
    if x4["wall"][2] >= 1:
        why.append("process wall does not confirm the call-time gain")
    for k in ("api_s", "wall"):
        env = [
            dict(
                corpus="text" if c.startswith("text") else "wikidata",
                threads=THREADS,
                point=d[c][k][0],
                lo=d[c][k][1],
                hi=d[c][k][2],
            )
            for c in (X4, DISTINCT, "text-x8", "text")
        ]
        status, lines = primary_tradeoff.assess(env)
        if status == "owner":
            why += [f"{k}: {x}" for x in lines]
        if d["random"][k][1] > 1 and d["random"][k][0] > 1.05:
            why.append(f"{k}: random is {d['random'][k][0]:.3f}")
    why += [
        f"{c}: peak RSS {v['rss_peak_ratio']:.3f}"
        for c, v in d.items()
        if v["rss_peak_ratio"] > 1.01
    ]
    return ("GAIN WITH GUARDS", why) if why else ("GAIN", [])


def table(name, d):
    print(f"\n## {name}\n")
    print(
        "| corpus | call ms | call ratio | wall ratio | CPU ratio | call sys ms | peak RSS MiB | RSS ratio | huge MiB |"
    )
    print("|---|--:|---|---|---|--:|--:|--:|--:|")
    f = lambda t: "{:.4f} [{:.4f}, {:.4f}]".format(*t)  # noqa: E731
    p = lambda v, s: " to ".join(f"{x * s:.1f}" for x in v)  # noqa: E731
    for c in [c for c in ORDER if c in d]:
        v = d[c]
        print(
            f"| {c} | {p(v['api_s_med'], 1e3)} | {f(v['api_s'])} | {f(v['wall'])} | {f(v['cpu'])} | "
            f"{p(v['call_sys_s_med'], 1e3)} | {p(v['rss_kb_med'], 1 / 1024)} | "
            f"{v['rss_peak_ratio']:.4f} | {p(v['huge_kib'], 1 / 1024)} |"
        )


def main():
    try:
        if sys.argv[1] == "smoke":
            rows = load(sys.argv[2])
            for r in rows:
                check(r, 4)
            need(
                {(r["corpus"], r["arm"]) for r in rows}
                == {(c, a) for c in KNOWN for a in (PLAIN, ASK)},
                "smoke is incomplete",
            )
            print(f"smoke: {len(rows)} runs exact, on the direct route, switch as asked")
            return
        d, j = cells(load(sys.argv[2]), ORDER), cells(load(sys.argv[3]), [X4, DISTINCT])
        thp = {r["thp"] for p in sys.argv[2:4] for r in load(p)}
        need(len(thp) == 1, f"huge-page policy changed during the run: {thp}")
        word, why = verdict(d)
        print(f"VERDICT: {word}" + "".join(f"\n- {x}" for x in why))
        print(f"\nHuge-page policy {thp.pop()}. The aligned build is reported and never decides.")
        table("Default build (deciding)", d)
        table("32-byte-aligned build", j)
        a, b = d[X4]["api_s_med"]
        print(
            f"\nWikidata x4 call: {a * 1e3:.1f} to {b * 1e3:.1f} ms, {(a - b) * 1e3:+.1f} ms recovered by batching alone."
        )
    except (Void, KeyError, TypeError, json.JSONDecodeError) as e:
        print(f"VOID: {e!r}")
        sys.exit(2)


if __name__ == "__main__":
    main()
