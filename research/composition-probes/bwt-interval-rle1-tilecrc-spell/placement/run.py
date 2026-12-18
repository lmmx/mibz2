"""One finite VM screen, every launch charged, no retries.

Run under a cooperative flock when sharing this VM. Verification, auditing
and the active test suite must finish before the first paid launch.
"""
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import platform
import random
import subprocess as sp
from time import perf_counter_ns

from measure import ARMS, COUNTS, DATA, HERE, PIN, RESULTS, ROOT, digest, executable, inputs, parse, read_rows, writer

CGROUP = Path("/sys/fs/cgroup")
SEED = 34810531
GUARDS = ("text", "random", "records", "runs")
FIELDS = ["slot", "case", "round", "arm", "utc", "process_ns", "user_us", "system_us",
          "process_minor", "process_major", "rss_kib", "voluntary", "involuntary", "load1",
          "group_us", "throttled_us", "nr_throttled", *COUNTS]


def order():
    rng = random.Random(SEED)
    for i in range(1, 9):
        arms = list(ARMS)
        rng.shuffle(arms)
        for arm in arms:
            yield "wiki4", i, arm
    for case in GUARDS:
        arms = list("SBQT")
        rng.shuffle(arms)
        for arm in arms:
            yield case, 1, arm


def utc():
    return datetime.now(timezone.utc).isoformat(timespec="milliseconds")


def output(*cmd):
    return sp.check_output(cmd, text=True, cwd=ROOT).strip()


def environment():
    return dict(
        start=utc(), revision=output("git", "rev-parse", "HEAD"), source=PIN,
        compiler=output("rustc", "-vV"), linux=platform.release(),
        cpu=next(s.split(": ")[-1] for s in Path("/proc/cpuinfo").read_text().splitlines()
                 if s.startswith("model name")),
        affinity=sorted(os.sched_getaffinity(0)), ticks=os.sysconf("SC_CLK_TCK"),
        page_bytes=os.sysconf("SC_PAGE_SIZE"), python=platform.python_version(),
        cpu_quota=(CGROUP / "cpu.max").read_text().strip(),
        memory_bytes=int((CGROUP / "memory.max").read_text()), seed=SEED,
        arms={arm: digest(executable(arm)) for arm in ARMS},
        validation={k: digest(RESULTS / k) for k in (
            "inputs.txt", "verification.tsv", "differential-small.tsv", "differential.tsv", "tests.txt")},
    )


def preflight():
    rows = read_rows(RESULTS / "verification.tsv")
    assert len(rows) == 80 and len(read_rows(RESULTS / "differential.tsv")) == 323
    assert len(read_rows(RESULTS / "differential-small.tsv")) == 323
    assert "Open 60 passed 5 ignored" in (RESULTS / "tests.txt").read_text()
    assert len(list(order())) == 56 and len(ARMS) == 5
    baseline = {}
    for case, (size, compressed, n, raw) in inputs().items():
        path = DATA / (case + ".bz2")
        assert path.stat().st_size == size and digest(path) == compressed
        for arm in ARMS:
            for audit in ("", "-audit-dev"):
                matching = [r for r in rows if r["name"] == case and r["mode"] == "service"
                            and r["arm"] == arm + audit]
                [row] = matching
                assert row["sha256"] == raw and int(row["bytes"]) == n
                if case == "wiki4":
                    assert int(row["workers"]) == 10 and n == 838800784
                    if audit and arm in "QT":
                        assert int(row["programs"]) == 932 and int(row["raw"]) == 838790648
                if not audit:
                    baseline[case, arm] = {k: int(row[k]) for k in COUNTS[:5]}
    return baseline


def counters():
    stats = {s.split()[0]: int(s.split()[1]) for s in (CGROUP / "cpu.stat").read_text().splitlines()}
    return [stats[k] for k in ("usage_usec", "throttled_usec", "nr_throttled")]


def child(slot, case, round_id, arm, log):
    cmd = [executable(arm), "service", "paid", DATA / (case + ".bz2")]
    load1 = os.getloadavg()[0]
    start = utc()
    log.write(f"{slot} {case} {round_id} {arm} {start}\n")
    log.flush()
    before = counters()
    tick = perf_counter_ns()
    with sp.Popen(cmd, stdout=sp.DEVNULL, stderr=sp.PIPE) as proc:
        line = proc.stderr.read().decode().strip()
        _, status, usage = os.wait4(proc.pid, 0)
        realtime = perf_counter_ns() - tick
        proc.returncode = os.waitstatus_to_exitcode(status)
    group, throttled, count = [j - i for i, j in zip(before, counters())]
    log.write(f"{proc.returncode} {line}\n")
    log.flush()
    assert proc.returncode == 0, line
    return dict(slot=slot, case=case, round=round_id, arm=arm, utc=start,
                process_ns=realtime, user_us=round(usage.ru_utime * 1e6),
                system_us=round(usage.ru_stime * 1e6), process_minor=usage.ru_minflt,
                process_major=usage.ru_majflt, rss_kib=usage.ru_maxrss,
                voluntary=usage.ru_nvcsw, involuntary=usage.ru_nivcsw, load1=load1,
                group_us=group, throttled_us=throttled, nr_throttled=count, **parse(line))


def main():
    assert __debug__, "assertions required"
    expect = preflight()
    env = environment()
    with (RESULTS / "environment.json").open("x") as f:
        print(json.dumps(env, indent=2, sort_keys=True), file=f)
    with (RESULTS / "paid.tsv").open("x") as f, (RESULTS / "launch.txt").open("x") as log:
        out = writer(f, FIELDS)
        for slot, (case, round_id, arm) in enumerate(order(), start=1):
            row = child(slot, case, round_id, arm, log)
            out.writerow(row)
            f.flush()
            assert 0 < row["api_ns"] <= row["wall_ns"] <= row["process_ns"]
            assert all(row[k] == v for k, v in expect[case, arm].items()), row
            print(slot, case, round_id, arm, flush=True)


if __name__ == "__main__":
    main()
