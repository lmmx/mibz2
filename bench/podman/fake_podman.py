#!/usr/bin/env python3
"""A stand-in for `podman` in the housing's hermetic tests (bench/test_podman_housing.py).

It proves wiring, never containment (bench/podman/ACCEPTANCE.md, layer H). Every call is
logged as JSON to $FAKE_PODMAN_LOG. `run` refuses any flag outside the housing's vocabulary
(exit 125), then:
  role=probe  prints a probe report consistent with the flags (FAKE_PODMAN_PROBE, a JSON object,
              overrides fields, to test that a mismatch refuses);
  role=fetch  exits FAKE_PODMAN_FETCH_RC (default 0);
  role=run    exits FAKE_PODMAN_RUN_RC without running when set, else runs the command natively,
              with container paths in its arguments, environment and working directory rewritten
              to their mount sources (a nested mount becomes a symlink for the run). Only the
              --env variables reach it, plus host PATH and the names in FAKE_PODMAN_PASS.
`info`, `image inspect`, `ps` and `rm` answer from FAKE_PODMAN_* settings and a state directory
of running containers ($FAKE_PODMAN_STATE).
"""

import json
import os
from pathlib import Path
import signal
import subprocess
import sys

ALLOWED = (
    "--rm",
    "--init",
    "--name=",
    "--label=",
    "--pull=never",
    "--cap-drop=ALL",
    "--security-opt=no-new-privileges",
    "--pids-limit=",
    "--userns=keep-id",
    "--read-only",
    "--hostname=",
    "--workdir=",
    "--network=none",
    "--http-proxy=false",
    "--memory=",
    "--memory-swap=",
    "--volume=",
    "--env=",
)


def log(entry):
    with open(os.environ["FAKE_PODMAN_LOG"], "a") as f:
        f.write(json.dumps(entry) + "\n")


def state():
    d = Path(os.environ["FAKE_PODMAN_STATE"])
    d.mkdir(parents=True, exist_ok=True)
    return d


def parse_run(argv):
    flags, i = [], 0
    while i < len(argv) and argv[i].startswith("--"):
        a = argv[i]
        if a not in ALLOWED and not any(a.startswith(p) for p in ALLOWED if p.endswith("=")):
            print(f"fake podman: {a} is not in the housing's vocabulary", file=sys.stderr)
            sys.exit(125)
        flags.append(a)
        i += 1
    return flags, argv[i], argv[i + 1 :]


def value(flags, prefix):
    return [f[len(prefix) :] for f in flags if f.startswith(prefix)]


def probe(flags):
    mem = value(flags, "--memory=")
    swap = value(flags, "--memory-swap=")
    mounts = [
        ["/", "ro" if "--read-only" in flags else "rw", "overlay"],
        ["/proc", "rw", "proc"],
        ["/dev", "rw", "tmpfs"],
        ["/dev/null", "rw", "devtmpfs"],
        ["/sys", "ro", "sysfs"],
        ["/sys/fs/cgroup", "ro", "cgroup2"],
        ["/tmp", "rw", "tmpfs"],
        ["/run", "rw", "tmpfs"],
        ["/run/.containerenv", "ro", "tmpfs"],
        ["/etc/hosts", "rw", "ext4"],
    ]
    for v in value(flags, "--volume="):
        host, target, mode = v.split(":")[:3]
        mounts.append([target, mode.split(",")[0], "ext4"])
    report = {
        "uid": os.getuid(),
        "cap": {
            k: "0000000000000000" if "--cap-drop=ALL" in flags else "000001ffffffffff"
            for k in ("CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb")
        },
        "no_new_privs": "1" if "--security-opt=no-new-privileges" in flags else "0",
        "memory_max": mem[0] if mem else "max",
        "swap_max": str(int(swap[0]) - int(mem[0])) if mem else "max",
        "pids_max": value(flags, "--pids-limit=")[0],
        "cpu_max": "max 100000",
        "affinity": sorted(os.sched_getaffinity(0)),
        "online_cpus": "0-3",
        "interfaces": ["lo"] if "--network=none" in flags else ["eth0", "lo"],
        "mounts": mounts,
        "env": sorted(v.split("=", 1)[0] for v in value(flags, "--env="))
        + ["HOSTNAME", "container"],
        "perf_event_paranoid": "2",
        "counters": {"task-clock": "available", "cycles": "Operation not permitted"},
        "toolchain": True,
    }
    report.update(json.loads(os.environ.get("FAKE_PODMAN_PROBE") or "{}"))
    print(json.dumps(report))
    return 0


def run(flags, image, cmd):
    role = (value(flags, "--label=mibz2.housing.role=") or ["?"])[0]
    log({"call": "run", "role": role, "flags": flags, "image": image, "cmd": cmd})
    if role == "probe":
        return probe(flags)
    if role == "fetch":
        return int(os.environ.get("FAKE_PODMAN_FETCH_RC", "0"))
    if os.environ.get("FAKE_PODMAN_RUN_RC"):
        return int(os.environ["FAKE_PODMAN_RUN_RC"])
    mounts = []
    for v in value(flags, "--volume="):
        host, target, _ = v.split(":")[:3]
        mounts.append((target, host))
    mounts.sort(key=lambda m: -len(m[0]))

    def host_of(s):
        for target, host in mounts:
            if s == target or s.startswith(target + "/"):
                return host + s[len(target) :]
        return s

    def container_of(s):
        for target, host in mounts:
            if s == host or s.startswith(host + "/"):
                return target + s[len(host) :]
        return s

    nested = []  # a nested mount's point, inside its parent's source, becomes a symlink
    for target, host in mounts:
        for parent, phost in mounts:
            if parent != target and target.startswith(parent + "/"):
                point = Path(phost) / target[len(parent) + 1 :]
                if point.is_dir() and not point.is_symlink() and not any(point.iterdir()):
                    point.rmdir()
                    point.symlink_to(host)
                    nested.append(point)
                break
    env = {"PATH": os.environ["PATH"]}
    for v in value(flags, "--env="):
        k, _, val = v.partition("=")
        env[k] = ":".join(host_of(p) for p in val.split(":")) if k == "PATH" else host_of(val)
    hidden = os.environ.get("FAKE_PODMAN_HOST_ONLY", "")  # (the host's own tools stay outside)
    host_path = [d for d in os.environ["PATH"].split(":") if d and d != hidden]
    env["PATH"] = ":".join([env["PATH"], *host_path])
    for k in filter(None, os.environ.get("FAKE_PODMAN_PASS", "").split(",")):
        if k in os.environ:
            env[k] = os.environ[k]
    name = value(flags, "--name=")[0]
    cwd = host_of((value(flags, "--workdir=") or ["/"])[0])
    try:
        # (its own process group: removing the "container" ends every process in it)
        proc = subprocess.Popen([host_of(a) for a in cmd], cwd=cwd, env=env, start_new_session=True)
        (state() / name).write_text(str(proc.pid))
        signal.signal(signal.SIGTERM, lambda *_: proc.terminate())
        rc = proc.wait()
    finally:
        (state() / name).unlink(missing_ok=True)
        for point in nested:
            point.unlink()
            point.mkdir()
        lst = Path(host_of("/out/submit-bundles"))
        if lst.is_file():  # what bundle.sh's realpath would have printed inside the container
            lst.write_text(
                "".join(container_of(line) + "\n" for line in lst.read_text().splitlines())
            )
    return rc


def main(argv):
    if argv[:1] == ["info"]:
        log({"call": "info"})
        if os.environ.get("FAKE_PODMAN_INFO_RC"):
            print("fake podman: info failed", file=sys.stderr)
            return int(os.environ["FAKE_PODMAN_INFO_RC"])
        info = {
            "version": {"Version": "5.fake"},
            "host": {
                "security": {"rootless": True},
                "cgroupVersion": "v2",
                "cgroupControllers": ["cpu", "memory", "pids"],
            },
        }
        info.update(json.loads(os.environ.get("FAKE_PODMAN_INFO") or "{}"))
        print(json.dumps(info))
        return 0
    if argv[:2] == ["image", "inspect"]:
        log({"call": "image", "args": argv[2:]})
        if os.environ.get("FAKE_PODMAN_NO_IMAGE"):
            return 125
        print("a" * 64)
        return 0
    if argv[:1] == ["ps"]:
        log({"call": "ps", "args": argv[1:]})
        for p in sorted(state().iterdir()):
            print(p.name)
        return 0
    if argv[:1] == ["rm"]:
        log({"call": "rm", "args": argv[1:]})
        for name in argv[1:]:
            p = state() / name
            if p.exists():
                try:
                    os.killpg(int(p.read_text()), signal.SIGKILL)
                except (ProcessLookupError, ValueError):
                    pass
                p.unlink(missing_ok=True)
        return 0
    if argv[:1] == ["run"]:
        flags, image, cmd = parse_run(argv[1:])
        return run(flags, image, cmd)
    print(f"fake podman: unsupported {argv[:2]}", file=sys.stderr)
    return 125


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
