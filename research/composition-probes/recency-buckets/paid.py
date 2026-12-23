"""One Linux child per invocation. CPU includes load and exit, wall is decode plus consumption and disposal."""

import os
import random
import subprocess as sp
import sys
from pathlib import Path

d = Path(sys.argv[1])
base, test = sys.argv[2:4]
n = int(sys.argv[4])
rounds = int(sys.argv[5])
label = sys.argv[6]
for corpus in sys.argv[7:]:
    arms = {"stock": base, "test": test}
    args = {
        k: [
            "taskset",
            "-c",
            "2" if n == 1 else "0-3",
            d / v / "probe",
            d / corpus,
            str(n),
        ]
        for k, v in arms.items()
    }
    ref = sp.check_output(
        [
            "bash",
            "-eo",
            "pipefail",
            "-c",
            'lbzip2 -dc -n4 "$1"|sha256sum',
            "--",
            str(d / corpus),
        ]
    ).split()[0]
    print(corpus, ref.decode(), flush=True)
    for k, cmd in args.items():
        got = sp.check_output(
            ["bash", "-eo", "pipefail", "-c", '"$@" dump|sha256sum', "--", *cmd]
        ).split()[0]
        assert got == ref, (k, got)
    path = Path("data") / f"{label}-{n}-{corpus}.tsv"
    expected = None
    with path.open("x") as f:
        for i in range(rounds + 1):
            for k in random.Random(824119 + 31 * i).sample(list(arms), 2):
                p = sp.Popen(args[k], stdout=sp.PIPE, text=True)
                msg = p.stdout.read()
                pid, status, r = os.wait4(p.pid, 0)
                p.returncode = os.waitstatus_to_exitcode(status)
                assert p.returncode == 0
                size, elapsed = map(int, msg.split())
                expected = expected or size
                assert expected == size
                print(
                    i,
                    k,
                    round(1e9 * (r.ru_utime + r.ru_stime)),
                    elapsed,
                    r.ru_maxrss,
                    size,
                    r.ru_minflt,
                    file=f,
                    flush=True,
                )
    sp.run([sys.executable, "score.py", path], check=True)
