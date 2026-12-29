"""Run only after check.sh and the library tests. Each row is one complete call."""

from pathlib import Path
import os, sys, subprocess, tempfile

out, corpus, result = map(Path, sys.argv[1:4])
cpu = int(os.environ.get("CPU", min(os.sched_getaffinity(0))))
os.sched_setaffinity(0, {cpu})
print("cpu", cpu, flush=True)


def exe(variant, layout):
    """Locate the statically linked probe for one layout."""
    return out / f"{variant}-{layout}" / "release/examples/seqprobe"


def run(variant, layout, name, api, n, arms):
    """Record one subprocess and attach its resource totals to its timing rows."""
    with tempfile.TemporaryFile() as f:
        proc = subprocess.Popen(
            [exe(variant, layout), corpus / (name + ".bz2"), api, str(n), arms], stdout=f
        )
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode:
            raise RuntimeError((name, proc.returncode))
        f.seek(0)
        for line in f.read().decode().splitlines():
            _, method, r, a, ns, size = line.split("\t")
            yield (
                layout,
                name,
                method,
                int(r),
                a,
                ns,
                size,
                usage.ru_maxrss,
                usage.ru_utime,
                usage.ru_stime,
                usage.ru_minflt,
            )


def cases():
    """Keep inputs and layouts in the same order for every screen."""
    for name in ["wikidata", "text", "records", "random", "onebyte", "pattern", "runs", "distinct"]:
        for api in ["read", "decode"]:
            for layout in ["default", "jcc"]:
                yield name, api, layout


if __name__ == "__main__":
    phase = sys.argv[4]
    with result.open("x") as fp:
        print(
            "layout corpus api round arm ns bytes peak_kib process_user_s process_sys_s minflt".replace(
                " ", "\t"
            ),
            file=fp,
        )

        def put(row):
            """Persist each timing row immediately."""
            print(*row, sep="\t", file=fp, flush=True)

        for name, api, layout in cases():
            if phase == "rss" and name != "wikidata":
                continue
            if phase == "rank" and name != "distinct":
                continue
            print(phase, layout, name, api, flush=True)
            n = 16 if name in ["wikidata", "text"] else 8 if name == "distinct" else 12
            if phase in ("screen", "rank"):
                arms = "0123" if name != "distinct" else ("02" if phase == "rank" else "03")
                for row in run("screen", layout, name, api, n, arms):
                    put(row)
            else:
                for r in range(1, (5 if phase == "rss" else n) + 1):
                    for a in "03" if r % 2 else "30":
                        v = "screen" if phase == "rss" else "base" if a == "0" else phase
                        for row in run(v, layout, name, api, 0, a):
                            put((*row[:3], r, *row[4:]))
