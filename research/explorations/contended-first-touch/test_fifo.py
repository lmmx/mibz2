#!/usr/bin/env python3
"""Protocol test for ft_run.py without a PMU: a fake `perf` that honours `--delay=-1 --control fifo:CTL,ACK` for
`stat` and `record` (reads `enable`/`disable`, answers `ack`), prints canned kernel-symbol reports and memory-controller
lines, so a VM or CI runner proves the bracket, the CSV and report parsing, the record shapes and that the scorer reads
them back. Real counts need the i9.

  test_fifo.py PROBE_BIN DUMP INPUT"""
import json, os, stat, subprocess, sys, tempfile, textwrap

FAKE = textwrap.dedent('''\
    #!/usr/bin/env python3
    import sys, os, subprocess, threading
    a = sys.argv[1:]
    if a[0] == "report":
        if os.environ.get("FAKE_NOSYM"):
            print("# Samples: 10 of event 'cycles:k'\\n    41.00%  [k] 0xffffffff81234567\\n    59.00%  [k] 0xffffffff81abcdef")
            sys.exit(0)
        print("# Samples: 10 of event 'cycles:k'\\n    41.00%  [k] clear_page_erms\\n    30.00%  [k] do_anonymous_page\\n    "
              "9.00%  [k] native_queued_spin_lock_slowpath\\n    20.00%  [k] zap_pte_range")
        sys.exit(0)
    assert a[0] in ("stat", "record"), a
    ctl = ack = out = None
    spec = ""
    i = 1
    cmd = []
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
    if a[0] == "record":
        open(out, "w").write("fake")
        sys.exit(p.returncode)
    names = []
    for e in spec.split(","):
        names.append(e.split("name=")[1].split("/")[0].split(",")[0] if "name=" in e else e)
    lines = ""
    for k, n in enumerate(names):
        unit = "MiB" if "uncore_imc" in n else ""
        v = state["enables"] if k == 0 else 1000 + k
        lines += f"{v},{unit},{n},1000000,100.00,,\\n"
    (open(out, "w") if out else sys.stderr).write(lines)
    sys.exit(p.returncode)
''')


def main():
    probe, dump, inp = sys.argv[1:4]
    here = os.path.dirname(os.path.abspath(__file__))
    with tempfile.TemporaryDirectory(prefix="ftfake-") as d:
        shim = os.path.join(d, "perf")
        open(shim, "w").write(FAKE)
        os.chmod(shim, os.stat(shim).st_mode | stat.S_IEXEC)
        env = {**os.environ, "PATH": d + os.pathsep + os.environ["PATH"], "FT_X": "1", "FT_BLOCKS": "12"}
        out = os.path.join(d, "o.jsonl")
        p = subprocess.run([sys.executable, "-I", os.path.join(here, "ft_run.py"), "probe"], env=env, capture_output=True, text=True)
        h = json.loads(p.stdout)
        assert all(h["groups"].values()) and h["imc"] and h["symbols"], h
        # kptr_restrict: addresses unresolved, the probe says so and the run goes on without a profile phase
        p2 = subprocess.run([sys.executable, "-I", os.path.join(here, "ft_run.py"), "probe"], env={**env, "FAKE_NOSYM": "1"}, capture_output=True, text=True)
        h2 = json.loads(p2.stdout)
        assert all(h2["groups"].values()) and not h2["symbols"], h2
        out2 = os.path.join(d, "o2.jsonl")
        subprocess.run([sys.executable, "-I", os.path.join(here, "ft_run.py"), "run", "--out", out2, "--bin", probe, "--dump", dump, "--input", inp, "--smoke"], env={**env, "FAKE_NOSYM": "1"}, check=True, capture_output=True)
        assert {json.loads(l)["phase"] for l in list(open(out2))[1:]} == {"time", "count", "imc"}
        subprocess.run([sys.executable, "-I", os.path.join(here, "ft_run.py"), "run", "--out", out, "--bin", probe, "--dump", dump, "--input", inp, "--smoke"], env=env, check=True)
        recs = [json.loads(l) for l in open(out)][1:]
        ph = {r["phase"] for r in recs}
        assert ph == {"time", "count", "imc", "profile"}, ph
        counted = [r for r in recs if r["phase"] == "count"]
        # one `enable` per bracket: the first event of every group reports how many the probe sent
        assert counted and all(r["counts"][list(r["counts"])[0]] == 1 for r in counted), [r["counts"] for r in counted[:2]]
        assert all("clear_page_erms" in r["profile"] for r in recs if r["phase"] == "profile")
        assert all(len(r["imc_units"]) == 2 for r in recs if r["phase"] == "imc")
    print("test_fifo.py: control-fifo brackets for stat and record, CSV and report parsing, record shapes ok")


main()
