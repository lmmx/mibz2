"""Adapt 16d56d5f's pool-contiguous-output/diagnostics/pressure.py to both allocators."""

import base64
import bz2
import hashlib
import os
import random
import resource
import subprocess
from pathlib import Path

here = Path(__file__).resolve().parent
t = here.parents[2] / "target/borrowed-mask-tour"


def limits():
    cap = 680 << 20
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_AS, (cap, cap))


for arm in ("stock", "dispatch"):
    flags = [] if arm == "stock" else ["--cfg", "dispatch"]
    subprocess.run(
        [
            "rustc",
            "--edition=2021",
            "-O",
            "--extern",
            f"mibz2={t / arm}/libmibz2_{arm}.rlib",
            *flags,
            here / "pressure.rs",
            "-o",
            t / arm / "pressure",
        ],
        check=True,
    )


def check(file, mission):
    with file.with_suffix(".raw").open("rb") as f:
        wanted = hashlib.file_digest(f, "sha256").hexdigest()
    print(file.stem, file.stat().st_size, wanted, flush=True)
    for pages in (False, True):
        for arm in ("stock", "dispatch"):
            env = {**os.environ, "MALLOC_ARENA_MAX": "2"}
            env.pop("GLIBC_TUNABLES", None)
            if pages:
                env["GLIBC_TUNABLES"] = "glibc.malloc.hugetlb=1"
            mode = "plain" if arm == "stock" else "prefix"
            with subprocess.Popen(
                [t / arm / "pressure", mode, file],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                preexec_fn=limits,  # noqa: PLW1509 - single-threaded parent
                env=env,
            ) as proc:
                actual = hashlib.file_digest(proc.stdout, "sha256").hexdigest()
                info = proc.stderr.read().decode().strip().replace("\n", " ")
                rc = proc.wait(timeout=90)
                print(
                    file.stem,
                    mode,
                    "hint" if pages else "default",
                    rc,
                    info,
                    flush=True,
                )
                assert rc or actual == wanted
                mission.append(rc == 0)


passed = []
check(t / "train.bz2", passed)
for size, level in [(1 << 20, 9), (1 << 20, 1), (64 << 10, 9)]:
    raw = base64.b64encode(random.Random(3430).randbytes(3 * size // 4))
    count = (80 << 20) // size
    p = t / f"level{level}-{size >> 10}KiB.bz2"
    p.write_bytes(bz2.compress(raw, compresslevel=level) * count)
    p.with_suffix(".raw").write_bytes(raw * count)
    check(p, passed)
assert all(passed)
