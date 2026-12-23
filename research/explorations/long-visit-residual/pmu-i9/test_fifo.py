#!/usr/bin/env python3
"""Protocol test for pmu_run.py without a PMU: a fake `perf` that honours `--delay=-1 --control
fifo:CTL,ACK` (as perf stat does: reads `enable`/`disable` lines, answers `ack`), so a VM or CI runner
proves the bracket, the CSV parsing and the record shape. Real counts need the i9."""
import json, os, stat, subprocess, sys, tempfile, textwrap

FAKE = textwrap.dedent('''\
    #!/usr/bin/env python3
    import sys, os, subprocess, threading
    a = sys.argv[1:]
    assert a[0] == "stat"
    ctl = ack = out = None
    spec = ""
    i = 1
    while i < len(a):
        if a[i] == "--control":
            ctl, ack = a[i + 1][5:].split(","); i += 2
        elif a[i] == "-e": spec = a[i + 1]; i += 2
        elif a[i] == "-o": out = a[i + 1]; i += 2
        elif a[i] == "--": cmd = a[i + 1:]; break
        else: i += 1
    state = {"enables": 0}
    th = None
    if ctl:
        def serve():
            cf = open(ctl); af = open(ack, "w")
            for line in cf:
                if line.strip() == "enable": state["enables"] += 1
                af.write("ack\\n"); af.flush()
        th = threading.Thread(target=serve, daemon=True); th.start()
    p = subprocess.run(cmd)
    if th: th.join(timeout=10)
    names = []
    for e in spec.split(","):
        names.append(e.split("name=")[1].split("/")[0].split(",")[0] if "name=" in e else e)
    # the first event reports how many `enable` commands the child sent
    lines = "".join(f"{state['enables'] if k == 0 else 1000 + k},,{n},1000000,100.00,,\\n" for k, n in enumerate(names))
    (open(out, "w") if out else sys.stderr).write(lines)
    sys.exit(p.returncode)
''')


def main():
    probe, dump, binp = sys.argv[1:4]
    with tempfile.TemporaryDirectory(prefix="lvfake-") as d:
        shim = os.path.join(d, "perf")
        open(shim, "w").write(FAKE)
        os.chmod(shim, os.stat(shim).st_mode | stat.S_IEXEC)
        env = {**os.environ, "PATH": d + os.pathsep + os.environ["PATH"]}
        here = os.path.dirname(os.path.abspath(__file__))
        out = os.path.join(d, "o.jsonl")
        p = subprocess.run([sys.executable, "-I", os.path.join(here, "pmu_run.py"), "probe"], env=env, capture_output=True, text=True)
        assert all(json.loads(p.stdout)["groups"].values()), p.stdout
        subprocess.run([sys.executable, "-I", os.path.join(here, "pmu_run.py"), "run", "--out", out, "--corpus", f"x1={dump}:4",
                        "--build", f"default={binp}", "--build", f"b034={binp}", "--repeats", "1", "--warm-reps", "2",
                        "--fresh-reps", "2", "--smoke"], env=env, check=True)
        recs = [json.loads(l) for l in open(out)][1:]
        assert recs and all(r["counts"] and all(v is not None for v in r["counts"].values()) for r in recs), recs[:2]
        fresh = [r for r in recs if r["mode"] == "count-fresh"]
        assert fresh
        # fresh brackets once per block-rep (4 blocks x 2 reps); warm brackets once
        assert {r["counts"]["cycles"] for r in fresh} == {8}, [r["counts"] for r in fresh]
        assert {r["counts"]["cycles"] for r in recs if r["mode"] == "count-warm"} == {1}
    print("test_fifo.py: control-fifo bracket, CSV parse and record shape ok")


main()
