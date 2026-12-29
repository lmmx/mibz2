"""Run only on the local machine. Does not queue, dispatch, fetch or publish."""

import argparse
import json
import os
import platform
import signal
import subprocess as sp
import tempfile
from pathlib import Path

from fixtures import sha
from identity import binaries, verify
from score import (
    ARMS,
    INPUTS,
    LAYOUTS,
    evidence,
    gate_plan,
    read,
    replay,
    require,
    timing_plan,
    validate,
)
from stage import PIN, ROOT


def host():
    """Check the physical target and collect machine evidence."""
    topology = Path("/proc/cpuinfo").read_text()
    require("i9-10900K" in topology and platform.machine() == "x86_64", "requires the i9-10900K")
    require(
        len(os.sched_getaffinity(0)) == 20 and os.sysconf("SC_PAGE_SIZE") == 4096,
        "affinity or pages",
    )
    require(
        not any(
            os.environ.get(k)
            for k in ["LD_PRELOAD", "GLIBC_TUNABLES", "TRANSFER_PERF", "MALLOC_PERTURB_"]
        ),
        "allocator or gate override",
    )
    require(
        "[madvise]" in Path("/sys/kernel/mm/transparent_hugepage/enabled").read_text(), "THP policy"
    )
    require(
        sp.check_output(["git", "rev-parse", "HEAD:src"], cwd=ROOT)
        == sp.check_output(["git", "rev-parse", PIN + ":src"], cwd=ROOT),
        "source moved",
    )
    return dict(
        mode="i9",
        cpu=topology,
        pages=os.sysconf("SC_PAGE_SIZE"),
        clk_tck=os.sysconf("SC_CLK_TCK"),
        allocator=platform.libc_ver(),
        thp=Path("/sys/kernel/mm/transparent_hugepage/enabled").read_text().strip(),
        cgroup=Path("/proc/self/cgroup").read_text(),
        uname=list(platform.uname()),
        affinity=sorted(os.sched_getaffinity(0)),
        perf=sp.check_output(["perf", "--version"], text=True),
    )


def command(args, env):
    """Run one timed child and bound the lifetime of its process group."""
    with sp.Popen(
        args, env=env, stdout=sp.PIPE, stderr=sp.PIPE, text=True, start_new_session=True
    ) as p:
        try:
            out, err = p.communicate(timeout=120)
        except BaseException:
            if p.poll() is None:
                os.killpg(p.pid, signal.SIGKILL)
            p.communicate()
            raise
        require(p.returncode == 0, err)
        return json.loads(out), err


def sample(inputs, bins, key, local=False, digest=None):
    """Price one fresh call, optionally bracketed by hardware counters."""
    phase, layout, name, i, arm = key
    exe = bins / arm / layout / "transfer"
    route = "public" if phase == "imc" else phase
    cmd = [exe, inputs / (name + ".bz2"), inputs / (name + ".raw"), "10", route]
    env = dict(os.environ, LC_ALL="C")
    env.pop("TRANSFER_PERF", None)
    if phase == "imc":
        require(not local, "no physical counters in rehearsal")
        with tempfile.TemporaryDirectory() as td:
            ctl, ack = Path(td, "ctl"), Path(td, "ack")
            os.mkfifo(ctl)
            os.mkfifo(ack)
            row, err = command(
                [
                    "perf",
                    "stat",
                    "-x,",
                    "--no-big-num",
                    "-o",
                    Path(td, "stat.csv"),
                    "-a",
                    "--delay=-1",
                    "--control",
                    f"fifo:{ctl},{ack}",
                    "-e",
                    "uncore_imc/data_reads/,uncore_imc/data_writes/",
                    "--",
                    *cmd,
                ],
                dict(env, TRANSFER_PERF=td),
            )
            row["perf"] = Path(td, "stat.csv").read_text().splitlines()
            row["diagnostics"] = err.splitlines()
    else:
        row, err = command(cmd, env)
        require(not err, err)
    return dict(row, key=list(key), binary=digest or sha(exe), sha=INPUTS[name][0], verified=True)


def main():
    """Run a rehearsal or the two stages of the physical proposal."""
    p = argparse.ArgumentParser()
    p.add_argument("mode", choices=["rehearse", "i9"])
    p.add_argument("inputs", type=Path)
    p.add_argument("bins", type=Path)
    p.add_argument("out", type=Path)
    a = p.parse_args()
    local = a.mode == "rehearse"
    info = {"mode": "rehearsal"} if local else host()
    verify(a.bins)
    binaries(a.bins)
    a.out.mkdir()
    (a.out / "machine.json").write_text(json.dumps(info, indent=2))
    for n, (digest, ref, size) in INPUTS.items():
        require(
            sha(a.inputs / (n + ".bz2")) == digest and sha(a.inputs / (n + ".raw")) == ref,
            "fixture " + n,
        )
    # Audit every frozen implementation separately before a physical run.
    with (a.out / "audit.txt").open("x") as f:
        for arm in ARMS:
            for layout in LAYOUTS:
                print(arm, layout, file=f, flush=True)
                sp.run(
                    [a.bins / arm / layout / "transfer_audit"], check=True, timeout=300, stdout=f
                )
    if local:
        with (a.out / "rehearsal.jsonl").open("x") as f:
            for layout in LAYOUTS:
                for arm in ARMS:
                    for n in INPUTS:
                        row = sample(a.inputs, a.bins, ("forced", layout, n, 0, arm), True)
                        require(
                            row["len"] == row["cap"] == INPUTS[n][2]
                            and 1 <= row["workers"] <= 10
                            and (n not in ("x4", "d1200", "trail", "x1") or row["workers"] == 10)
                            and row["major"] == 0,
                            "forced attempt",
                        )
                        print(json.dumps(row), file=f, flush=True)
        print("Rehearsal only")
        return
    path = a.out / "rows.jsonl"
    digests = evidence(path)

    def collect(keys):
        with path.open("a") as f:
            for key in keys:
                digest = digests[key[1], key[4]]
                row = sample(a.inputs, a.bins, key, digest=digest)
                print(json.dumps(row), file=f, flush=True)
                validate(row, key, digests)

    collect(gate_plan())
    collect(timing_plan(read(path, True, expected=digests)))
    binaries(a.bins)
    scores = replay(path)
    (a.out / "score.json").write_text(json.dumps(scores, allow_nan=False, indent=2))
    for arm, v in scores.items():
        print(arm, v["verdict"], v["reasons"])


def interrupted(signum, _frame):
    """Let command() reap its process group on the runner's budget timeout."""
    raise SystemExit(128 + signum)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, interrupted)
    main()
