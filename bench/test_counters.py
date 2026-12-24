"""bench/counters.py driven for real with stand-ins: a stub `perf` (writing perf stat's CSV,
counted, unsupported, not counted or multiplexed as told) and a stub `ab child`. The run's
records are checked, the report reads a complete run, and every defect leaves no report.

    python3 bench/test_counters.py
"""

import io
import json
import os
import stat
import subprocess
import sys
import tempfile
from contextlib import redirect_stdout
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import counters  # noqa: E402

PERF = r"""#!/usr/bin/env python3
import os, subprocess, sys
a = sys.argv[1:]
out = a[a.index("-o") + 1]
events = a[a.index("-e") + 1].split(",")
cmd = a[a.index("--") + 1:]
if cmd[0] == "taskset":
    cmd = cmd[3:]
p = subprocess.run(cmd)
mode = os.environ.get("STUB_PERF", "ok")
arm = cmd[2]
with open(out, "w") as f:
    for i, e in enumerate(events):
        v = 1000000 * (i + 1) * (2 if "stop" in arm else 1)
        if mode == "unsupported" and e == "ld_blocks.store_forward":
            f.write(f"<not supported>,,{e},0,100.00,,\n")
        elif mode == "notcounted" and e == "branch-misses":
            f.write(f"<not counted>,,{e},0,0.00,,\n")
        elif mode == "multiplexed" and e == "LLC-load-misses":
            f.write(f"{v},,{e},500,50.00,,\n")
        else:
            f.write(f"{v},,{e},1000,100.00,,\n")
sys.exit(p.returncode)
"""
CHILD = r"""#!/usr/bin/env python3
import json, os, sys
if os.environ.get("STUB_CHILD") == "fail" and "stop" in sys.argv[2]:
    sys.exit(3)
print(json.dumps({"wall": 0.5, "out": 209700196, "hash": "h", "err": ""}))
"""


def setup():
    d = Path(tempfile.mkdtemp())
    for name, body in (("perf", PERF), ("ab", CHILD), ("ab2", CHILD)):
        p = d / name
        p.write_text(body)
        p.chmod(p.stat().st_mode | stat.S_IEXEC)
    return d


def go(d, env, reps=2, report_reps=None):
    out = d / "c.jsonl"
    e = {**os.environ, "PATH": f"{d}:{os.environ['PATH']}", **env}
    subprocess.run(
        [
            sys.executable,
            str(HERE / "counters.py"),
            "run",
            "--ab",
            str(d / "ab"),
            "--arm",
            "mibz2-workers-lazy",
            "--arm",
            "mibz2-workers-stop15",
            "--threads",
            "1",
            "--reps",
            str(reps),
            "--file",
            "x.bz2",
            "--out",
            str(out),
        ],
        env=e,
        capture_output=True,
        check=True,
    )
    buf = io.StringIO()
    with redirect_stdout(buf):
        code = counters.main(
            [
                "counters.py",
                "report",
                str(out),
                "--ref",
                "mibz2-workers-lazy",
                "--cand",
                "mibz2-workers-stop15",
                "--threads",
                "1",
                "--reps",
                str(report_reps or reps),
            ]
        )
    return code, buf.getvalue()


WALK_PERF = r"""#!/usr/bin/env python3
import os, subprocess, sys
a = sys.argv[1:]
out = a[a.index("-o") + 1]
events = a[a.index("-e") + 1].split(",")
cmd = a[a.index("--") + 1:]
if cmd[0] == "taskset":
    cmd = cmd[3:]
p = subprocess.run(cmd)
mode = os.environ.get("STUB_WALK", "pass")
arm, t = cmd[2], int(cmd[3])
base = {"cycles": 1e9, "instructions": 2e9, "cycle_activity.stalls_total": 5e8,
        "cycle_activity.stalls_mem_any": 3e8, "cycle_activity.stalls_l3_miss": 2e8,
        "cycles:u": 9e8, "cycles:k": 1e8, "task-clock": 400.5}
hot = arm == "mibz2-occ-8-32" and t == 10
with open(out, "w") as f:
    for e in events:
        v = base.get(e, 1e6)
        if hot and mode in ("pass", "notl3") and e == "task-clock":
            v *= 1.35
        if hot and mode == "pass" and e in ("cycle_activity.stalls_l3_miss", "cycle_activity.stalls_mem_any"):
            v *= 3
        if hot and mode == "notl3" and e == "cycles:k":
            v *= 3
        unit = "msec" if e == "task-clock" else ""
        f.write(f"{v if e == 'task-clock' else int(v)},{unit},{e},1000,100.00,,\n")
sys.exit(p.returncode)
"""


def walk_cases(d):
    """`--events walk` and `cores`: the frozen verdict on stub counts, and its VOIDs"""
    w = d / "walk"
    w.mkdir()
    (w / "perf").write_text(WALK_PERF)
    (w / "perf").chmod(0o755)
    results = []
    for mode, verdict in (("pass", "PASS"), ("nocliff", "NO-CLIFF"), ("notl3", "NOT-L3")):
        out = w / f"{mode}.jsonl"
        e = {**os.environ, "PATH": f"{w}:{os.environ['PATH']}", "STUB_WALK": mode}
        subprocess.run(
            [
                sys.executable,
                str(HERE / "counters.py"),
                "run",
                "--ab",
                str(d / "ab"),
                "--arm",
                "mibz2-occ-8-32",
                "--arm",
                "mibz2-occ-6-24",
                "--threads",
                "8,10",
                "--reps",
                "3",
                "--file",
                "x.bz2",
                "--out",
                str(out),
                "--events",
                "walk",
                "--settle",
                "0.01",
            ],
            env=e,
            capture_output=True,
            check=True,
        )
        recs = [json.loads(line) for line in open(out)]
        buf = io.StringIO()
        with redirect_stdout(buf):
            code = counters.main(
                [
                    "counters.py",
                    "cores",
                    str(out),
                    "--primary",
                    "mibz2-occ-8-32",
                    "--control",
                    "mibz2-occ-6-24",
                    "--low",
                    "8",
                    "--high",
                    "10",
                    "--reps",
                    "3",
                ]
            )
        text = buf.getvalue()
        ok = (
            code == 0
            and len(recs) == 2 * 2 * 3 * 4
            and all("rusage" in r for r in recs)
            and f"Verdict (registration docs/journal/2026-11-30-text-walk-l3/registration.md): {verdict}\n"
            in text
        )
        results.append(ok)
        print(
            f"{'ok  ' if ok else 'FAIL'} cores on stub counts ({mode}): exit {code}, wants {verdict}"
        )
        if not ok:
            print(text)
    # a record with no resource usage, and the wrong event set, leave no verdict
    lines = open(w / "pass.jsonl").read().splitlines()
    r = json.loads(lines[0])
    del r["rusage"]
    (w / "norusage.jsonl").write_text("\n".join([json.dumps(r)] + lines[1:]) + "\n")
    for name, path, extra, phrase in (
        ("no resource usage", w / "norusage.jsonl", [], "no resource usage"),
        (
            "the default events",
            w / "pass.jsonl",
            ["--events", "default"],
            "cores needs --events walk or snoop",
        ),
        ("a missing rep", w / "pass.jsonl", ["--reps", "4"], "runs missing"),
    ):
        buf = io.StringIO()
        with redirect_stdout(buf):
            code = counters.main(
                [
                    "counters.py",
                    "cores",
                    str(path),
                    "--primary",
                    "mibz2-occ-8-32",
                    "--control",
                    "mibz2-occ-6-24",
                    "--low",
                    "8",
                    "--high",
                    "10",
                    "--reps",
                    "3",
                    *extra,
                ]
            )
        text = buf.getvalue()
        ok = code == 1 and text.startswith("VOID") and phrase in text and "Verdict" not in text
        results.append(ok)
        print(f"{'ok  ' if ok else 'FAIL'} cores VOID on {name}: exit {code}")
        if not ok:
            print(text)
    # perf's msec task-clock keeps its fraction
    f = w / "p.csv"
    f.write_text("400.50,msec,task-clock,1000,100.00,,\n12,,cycles:u,1000,100.00,,\n")
    got = counters.parse_perf(f)
    ok = got["task-clock"][0] == 400.5 and got["cycles:u"][0] == 12
    results.append(ok)
    print(f"{'ok  ' if ok else 'FAIL'} parse_perf keeps task-clock's fraction")
    # the frozen rule's thresholds, as the registration states them
    ok = counters.VERDICT_RULE == {
        "cliff_min": 1.15,
        "l3_time_min": 1.5,
        "l3_reps_above_one": 10 / 12,
        "instructions_band": (0.98, 1.02),
        "over_control_min": 1.3,
        "explained_min": 0.5,
    }
    results.append(ok)
    print(f"{'ok  ' if ok else 'FAIL'} the frozen rule is the registration's")
    return results


SNOOP_PERF = r"""#!/usr/bin/env python3
import os, re, subprocess, sys
a = sys.argv[1:]
out = a[a.index("-o") + 1]
events = re.findall(r"cpu/[^/]*/|[^,]+", a[a.index("-e") + 1])
cmd = a[a.index("--") + 1:]
if cmd[0] == "taskset":
    cmd = cmd[3:]
p = subprocess.run(cmd)
mode = os.environ.get("STUB_SNOOP", "sharing")
names = os.environ.get("STUB_NAMES", "name")
arm, t = cmd[2], int(cmd[3])
base = {"cycles": 1e9, "instructions": 2e9, "cycle_activity.stalls_total": 5e8,
        "cycle_activity.stalls_mem_any": 3e8, "cycle_activity.stalls_l3_miss": 2e8,
        "cycles:u": 9e8, "cycles:k": 1e8, "task-clock": 400.5,
        "load_l2_hit": 5e7, "load_l3_hit": 1e7, "xsnp_none": 8e6, "xsnp_miss": 1e5, "xsnp_hit": 1e6,
        "xsnp_hitm": 9e5, "offcore_ddr": 2e7, "offcore_ddr_occupancy": 2e9, "offcore_ddr_cycles": 3e8,
        "l2_miss": 3e7, "l2_rfo_miss": 1e6, "mo_clears": 1e4}
hot = arm == "mibz2-occ-8-32" and t == 10
scale = {
    "task-clock": 1.0 if mode == "nocliff" else 1.35,
    "cycle_activity.stalls_mem_any": 0.9 if mode == "shifted" else 1.6,
    "offcore_ddr_cycles": 1.0 if mode == "incore" else 1.5,
    "xsnp_hit": 2.0 if mode == "sharing" else 1.0,
    "xsnp_hitm": 2.0 if mode == "sharing" else 1.0,
    "offcore_ddr_occupancy": {"contention": 1.4, "sharing": 1.3}.get(mode, 1.0),
}
with open(out, "w") as f:
    for e in events:
        name = e.split("name=", 1)[1].rstrip("/") if "name=" in e else e
        v = base.get(name, 1e6) * (scale.get(name, 1.0) if hot else 1.0)
        shown = e if names == "raw" else name
        if mode == "unsupported" and name == "xsnp_hitm":
            f.write(f"<not supported>,,{shown},0,100.00,,\n")
            continue
        unit = "msec" if name == "task-clock" else ""
        f.write(f"{v if name == 'task-clock' else int(v)},{unit},{shown},1000,100.00,,\n")
sys.exit(p.returncode)
"""


def snoop_cases(d):
    """`--events snoop` and `cores`: the frozen (3) verdicts on stub counts, and its VOIDs"""
    w = d / "snoop"
    w.mkdir()
    (w / "perf").write_text(SNOOP_PERF)
    (w / "perf").chmod(0o755)
    reg = "docs/journal/2026-11-30-text-walk-snoop/registration.md"
    results = []

    def cell(mode, names="name", reps=3):
        out = w / f"{mode}-{names}.jsonl"
        e = {
            **os.environ,
            "PATH": f"{w}:{os.environ['PATH']}",
            "STUB_SNOOP": mode,
            "STUB_NAMES": names,
        }
        subprocess.run(
            [
                sys.executable,
                str(HERE / "counters.py"),
                "run",
                "--ab",
                str(d / "ab"),
                "--arm",
                "mibz2-occ-8-32",
                "--arm",
                "mibz2-occ-6-24",
                "--threads",
                "8,10",
                "--reps",
                str(reps),
                "--file",
                "x.bz2",
                "--out",
                str(out),
                "--events",
                "snoop",
            ],
            env=e,
            capture_output=True,
            check=True,
        )
        buf = io.StringIO()
        with redirect_stdout(buf):
            code = counters.main(
                [
                    "counters.py",
                    "cores",
                    str(out),
                    "--primary",
                    "mibz2-occ-8-32",
                    "--control",
                    "mibz2-occ-6-24",
                    "--low",
                    "8",
                    "--high",
                    "10",
                    "--reps",
                    str(reps),
                    "--events",
                    "snoop",
                ]
            )
        return out, code, buf.getvalue()

    for mode, names, verdict in (
        ("sharing", "name", "SHARING"),
        ("contention", "name", "CONTENTION"),
        ("incore", "name", "IN-CORE"),
        ("shifted", "name", "SHIFTED"),
        ("nocliff", "name", "NO-CLIFF"),
        ("unlocated", "name", "UNLOCATED"),
        ("sharing", "raw", "SHARING"),
    ):
        out, code, text = cell(mode, names)
        recs = [json.loads(line) for line in open(out)]
        by = {r.get("counts_by") for r in recs}
        ok = (
            code == 0
            and len(recs) == 2 * 2 * 3 * 8
            and f"Verdict (registration {reg}): {verdict}\n" in text
            and by == ({"name"} if names == "name" else {"name", "order"})
            and all(
                {"xsnp_hit", "xsnp_hitm", "xsnp_miss"} <= set(r["counts"])
                for r in recs
                if r["group"] == 5
            )
        )
        results.append(ok)
        print(
            f"{'ok  ' if ok else 'FAIL'} cores --events snoop on stub counts ({mode}, perf prints {names}): "
            f"exit {code}, wants {verdict}"
        )
        if not ok:
            print(text)
    out, code, text = cell("unsupported")
    ok = (
        code == 1
        and text.startswith("VOID")
        and "xsnp_hitm not counted" in text
        and "Verdict" not in text
    )
    results.append(ok)
    print(
        f"{'ok  ' if ok else 'FAIL'} cores --events snoop VOID on an unsupported event: exit {code}"
    )
    if not ok:
        print(text)
    # the encodings, and their names in the counts
    ok = (
        counters.raw("xsnp_hitm", 0xD2, 0x04) == "cpu/event=0xd2,umask=0x04,name=xsnp_hitm/"
        and counters.raw("offcore_ddr_cycles", 0x60, 0x01, cmask=1)
        == "cpu/event=0x60,umask=0x01,cmask=1,name=offcore_ddr_cycles/"
        and counters.label(counters.raw("l2_miss", 0x24, 0x3F)) == "l2_miss"
        and counters.label("cycles:u") == "cycles:u"
        and all(len(g) == 4 and g[0] == "cycles" for g in counters.EVENT_SETS["snoop"])
    )
    results.append(ok)
    print(f"{'ok  ' if ok else 'FAIL'} the snoop encodings and labels")
    # the frozen rule's thresholds, as the registration states them
    ok = counters.SNOOP_RULE == {
        "cliff_min": 1.15,
        "replicated_min": 1.3,
        "offcore_explained_min": 0.4,
        "snoop_min": 1.5,
        "snoop_share_min": 0.10,
        "latency_min": 1.2,
        "reps_above_one": 10 / 12,
        "over_control_snoop_min": 1.3,
        "over_control_latency_min": 1.15,
        "traffic_band": (0.9, 1.1),
    }
    results.append(ok)
    print(f"{'ok  ' if ok else 'FAIL'} the frozen (3) rule is the registration's")
    return results


def main():
    d = setup()
    cases = [
        ("a complete run", {}, 0, "IPC", None),
        (
            "an unsupported event",
            {"STUB_PERF": "unsupported"},
            1,
            "ld_blocks.store_forward not counted",
            None,
        ),
        ("an event not counted", {"STUB_PERF": "notcounted"}, 1, "branch-misses not counted", None),
        (
            "a multiplexed event",
            {"STUB_PERF": "multiplexed"},
            1,
            "multiplexed (50.0% enabled)",
            None,
        ),
        ("a decode failed", {"STUB_CHILD": "fail"}, 1, "the run failed", None),
        ("runs missing", {}, 1, "runs missing", 3),
    ]
    results = []
    for name, env, code, phrase, rr in cases:
        got, out = go(d, env, report_reps=rr)
        ok = got == code and phrase in out
        results.append(ok)
        print(
            f"{'ok  ' if ok else 'FAIL'} {name}: exit {got}, {'found' if phrase in out else 'missing'} {phrase!r}"
        )
        if not ok:
            print(out)
    got, out = go(d, {})
    ok = "1.0000" not in out.split("cycles", 1)[1].splitlines()[0] and "2.0000" in out
    results.append(ok)
    print(f"{'ok  ' if ok else 'FAIL'} the ratio reads the stub's 2 for the candidate")
    # the L2 events, the reference from another build's harness (`NAME@EXE`)
    out_file = d / "l2.jsonl"
    ref = f"mibz2-workers-lazy@{d / 'ab2'}"
    e = {**os.environ, "PATH": f"{d}:{os.environ['PATH']}"}
    subprocess.run(
        [
            sys.executable,
            str(HERE / "counters.py"),
            "run",
            "--ab",
            str(d / "ab"),
            "--arm",
            ref,
            "--arm",
            "mibz2-workers-stop15",
            "--threads",
            "10",
            "--reps",
            "2",
            "--file",
            "x.bz2",
            "--out",
            str(out_file),
            "--events",
            "l2",
        ],
        env=e,
        capture_output=True,
        check=True,
    )
    recs = [json.loads(line) for line in open(out_file)]
    buf = io.StringIO()
    with redirect_stdout(buf):
        code = counters.main(
            [
                "counters.py",
                "report",
                str(out_file),
                "--ref",
                ref,
                "--cand",
                "mibz2-workers-stop15",
                "--threads",
                "10",
                "--reps",
                "2",
                "--events",
                "l2",
            ]
        )
    out = buf.getvalue()
    ok = (
        code == 0
        and len(recs) == 4
        and {r["arm"] for r in recs} == {ref, "mibz2-workers-stop15"}
        and all(
            set(r["counts"]) == {"cycles", "instructions", "l2_rqsts.miss", "l2_rqsts.references"}
            for r in recs
        )
        and "L2 misses" in out
        and "2.0000" in out
    )
    results.append(ok)
    print(
        f"{'ok  ' if ok else 'FAIL'} the L2 events, the reference another build's: exit {code}, {len(recs)} records"
    )
    if not ok:
        print(out)
    results += walk_cases(d)
    results += snoop_cases(d)
    failed = results.count(False)
    print(f"\n{len(results) - failed} of {len(results)} checks pass")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
