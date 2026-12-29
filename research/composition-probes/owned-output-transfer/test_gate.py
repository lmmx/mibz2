"""Exercise the real measurement executable against a local FIFO peer. No perf."""

import argparse
import bz2
import json
import os
import select
import subprocess as sp
import tempfile
from pathlib import Path

from score import ARMS, LAYOUTS, require


def control(exe, path, bad, route):
    """Check both acknowledgments, including replies split by NUL and CR."""
    with tempfile.TemporaryDirectory() as td:
        ctl = Path(td) / "ctl"
        ack = Path(td) / "ack"
        os.mkfifo(ctl)
        os.mkfifo(ack)
        with ctl.open("r+b", buffering=0) as cmd, ack.open("r+b", buffering=0) as ret:
            with sp.Popen(
                [exe, path / "z", path / "ref", "10", route],
                stdout=sp.PIPE,
                stderr=sp.PIPE,
                env=dict(os.environ, TRANSFER_PERF=td),
            ) as child:
                try:
                    for token in (b"enable\n", b"disable\n"):
                        pending = b""
                        while len(pending) < len(token):
                            require(select.select([cmd], [], [], 10)[0], "missing control token")
                            pending += cmd.read(64)
                        require(pending == token, f"wrong control sequence {pending!r}")
                        require(child.poll() is None, "ack bypassed")
                        if bad == token:
                            ret.write(b"err\n")
                            break
                        ret.write(b"ack\r\n\x00")
                    out, err = child.communicate(timeout=15)
                finally:
                    if child.poll() is None:
                        child.kill()
                if bad:
                    require(child.returncode != 0 and not out and err, "bad ack accepted")
                else:
                    require(child.returncode == 0 and not err, "failed control")
                    row = json.loads(out)
                    require(row["len"] == (path / "ref").stat().st_size, "wrong output")
                    require((row["workers"] == 0) == (route == "public"), "wrong route")


def check(exe):
    """Exercise both routes, both broken responses and every reference mismatch."""
    with tempfile.TemporaryDirectory() as td:
        p = Path(td)
        raw = bytes(range(251)) * 888
        (p / "z").write_bytes(bz2.compress(raw))
        (p / "ref").write_bytes(raw)
        for route in ("public", "forced"):
            for bad in (None, b"enable\n", b"disable\n"):
                control(exe, p, bad, route)
        env = os.environ.copy()
        env.pop("TRANSFER_PERF", None)
        for wrong in (raw[:-1], raw + b"x", raw[:65536] + b"!" + raw[65537:]):
            require(wrong != raw, "control reference")
            (p / "ref").write_bytes(wrong)
            run = sp.run(
                [exe, p / "z", p / "ref", "10", "public"],
                env=env,
                timeout=15,
                capture_output=True,
                check=False,
            )
            require(run.returncode and not run.stdout and run.stderr, "bad reference accepted")
    print(
        exe.parent.parent.name,
        exe.parent.name,
        "2 controls, 4 bad acks and 3 wrong outputs checked",
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    args = parser.parse_args()
    for arm in ARMS:
        for layout in LAYOUTS:
            check(args.root / arm / layout / "transfer")
