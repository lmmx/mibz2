"""Conserve every clock per job, validate every arm, and replay the observed service."""

import csv
import gzip
import io
import sys
from collections import defaultdict
from statistics import median

from collect import SIZES, schedule
from evidence import TARGET, D, read, tsv
from scheduler import observed
from timeline import PHASES, parse


def check(phase, hashes):
    jobs = read(D / (phase + ".tsv"))
    expected = list(schedule(phase))
    assert len(jobs) == len(expected)
    for i, (r, job) in enumerate(zip(jobs, expected)):
        assert r["phase"] == phase and int(r["seq"]) == i
        key = (
            r["layout"],
            r["file"],
            int(r["workers"]),
            int(r["round"]),
            r["build"],
            int(r["extra"]) + 2 * int(r["prep"]),
            r["mode"],
            bool(int(r["exact"])),
        )
        assert job == key
        assert int(r["size"]) == SIZES[r["file"]]
        if r["mode"] == "direct":
            assert int(r["fallback"]) == 0
        if r["mode"] == "refuse":
            assert int(r["fallback"]) == 1
        assert hashes.setdefault(r["file"], r["hash"]) == r["hash"]
        assert (r["build"] == "stock") == (r["trace"] == "-")
    print(
        phase,
        len(jobs),
        "calls",
        sum(int(r["exact"]) for r in jobs),
        "full comparisons",
        flush=True,
    )
    return jobs


def series(phase, jobs):
    service = []
    bins = defaultdict(list)
    for r in jobs:
        if (
            r["trace"] == "-"
            or r["file"] not in (TARGET, "wikidata", "wikidata-h06")
            or r["mode"] != "direct"
        ):
            continue
        extra, prep, w = int(r["extra"]), int(r["prep"]), int(r["workers"])
        d, blocks = parse(D / r["trace"], r["file"], extra, prep)
        assert d["w"] == w and d["epoch"] + d["prepare"] <= int(r["ns"])
        assert d["prep_limit"] >= int(r["size"])
        assert d["added"] > 0 if extra else d["added"] == 0
        if r["file"] == TARGET:
            assert d["rank_path"] == 928 and d["blocks"] == 1724 and d["bands"] == 2451480
            assert d["rank_bytes"] == 835165292 and d["other_chases"] == 4
        d["api"] = int(r["ns"])
        d["fresh_equiv"] = d["api"] - d["prepare"]
        d["extern"] = d["fresh_equiv"] - d["epoch"]
        d["kernel"] = int(r["sticks"]) * 10**7
        d["user"] = int(r["uticks"]) * 10**7
        base = observed(blocks, w)
        assert abs(base.work - d["total"]) < 1e-5
        d["model_wall"] = base.wall
        d["model_direct"] = base.direct
        d["model_window"] = base.window_idle
        d["model_tail"] = base.end_idle
        d["model_idle"] = base.idle
        d["model_peak"] = base.peak
        d["model_last"] = base.last
        d["model_residual"] = d["epoch"] - base.wall
        for k in ("again", "added"):
            cut = observed(blocks, w, lambda b: b[k])
            assert abs(base.work - cut.work - d[k]) < 1e-5
            d["save_" + k] = base.wall - cut.wall
            d["pass_" + k] = (base.wall - cut.wall) * w / d[k] if d[k] else 0.0
        d["outside_jobs"] = d["api"] - d["prepare"] - d["active"] / w
        d["docked"] = d["total"] / w
        d["headroom"] = d["api"] - d["prepare"] - d["work"] / w
        service.append(
            {
                k: r[k]
                for k in (
                    "trace",
                    "layout",
                    "file",
                    "round",
                    "seq",
                    "extra",
                    "prep",
                    "rss_kb",
                    "minor",
                    "major",
                )
            }
            | d
        )
        if phase in ("main", "over") and not extra and not prep:
            for x in blocks:
                bins[(r["layout"], x["i"])].append(x)
    tsv(D / f"service-{phase}.tsv", service)
    if bins:
        panel = io.StringIO()
        fields = [
            "layout",
            "block",
            "size",
            "rank_path",
            "bands",
            "page_codes_max",
            "direct_n",
            "repeats",
            "moved_n",
            "claim",
            "total",
            "plan",
            "write",
            *PHASES,
        ]
        output = csv.DictWriter(panel, fields, delimiter="\t", lineterminator="\n")
        output.writeheader()
        for (layout, i), xs in sorted(bins.items()):
            x = xs[0]
            assert len(xs) == (12 if phase == "main" else 8)
            assert all(
                (x["rank_path"], x["size"], x["bands"]) == (u["rank_path"], u["size"], u["bands"])
                for u in xs
            )
            y = dict(
                layout=layout,
                block=i,
                size=x["size"],
                rank_path=x["rank_path"],
                bands=x["bands"],
                page_codes_max=max(u["page_codes"] for u in xs),
                direct_n=sum(u["direct"] for u in xs),
                repeats=len(xs),
                moved_n=sum(u["moved"] for u in xs),
            )
            for k in ["claim", "total", "plan", "write", *PHASES]:
                y[k] = median(u[k] for u in xs)
            output.writerow(y)
        (D / f"blocks-{phase}.tsv.gz").write_bytes(
            gzip.compress(panel.getvalue().encode(), mtime=0)
        )
    print(phase, len(service), "epoch traces balanced", flush=True)


if __name__ == "__main__":
    hashes = {}
    for name in sys.argv[1:] or ("main", "over", "guards", "checks", "verify", "dose"):
        rows = check(name, hashes)
        if name not in ("guards", "verify"):
            series(name, rows)
