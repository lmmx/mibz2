"""Check witnesses, enforce sequencing and preserve all rows, including the warm-up."""

import gzip
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from record import WIKI, D, ledger, read, sha


def valid(w):
    """Verify executable hashes, both sets of witnesses and question inputs."""
    assert 2 in os.sched_getaffinity(0)
    for label in "DJ":
        digest = sha(w / ("lookup-" + label))
        build = D / "lookup-build.txt"
        assert digest in build.read_text()
        assert sha(D / ("loop-" + label + ".asm")) in (D / "lookup-build.txt").read_text()
    columns = {
        (r["case"], r["layout"], int(r["place"])): r["file_sha256"] for r in read(D / "columns.tsv")
    }
    fam = {(r["case"], r["layout"], int(r["place"])): r for r in read(D / "geometry.tsv")}
    for name, count in zip(WIKI[1:], (232, 136)):
        table = read(D / (name + "-questions.tsv"))
        qdir = w / (name + "-questions")
        files = sorted(qdir.glob("*.q"))
        assert len(table) == count
        assert len(files) == sum(int(r["eligible"]) for r in table)
        subprocess.run(
            ["sha256sum", "--quiet", "-c", D / (name + "-questions.sha256")], cwd=qdir, check=True
        )
        for row in table:
            k = int(row["place"])
            assert (qdir / f"{k:05}.q").is_file() == (row["eligible"] == "1")
            for l in "DJ":
                f = fam[name, l, k]
                assert all(row[key] == f[key] for key in ("m", "max_occ", "pairs"))
                assert row["K"] == f["crossings"]
                assert (
                    sha(w / "dumps" / name / "direct" / l / f"{k:05}.ranks")
                    == columns[name, l, k]
                    == columns[name, "D", k]
                )
                assert (
                    sha(w / (name + "-" + l + "-orbits") / f"{k:05}.bin")
                    == f["family_sha256"]
                    == fam[name, "D", k]["family_sha256"]
                )
        print(name, count, len(files), "input checks passed", flush=True)


def run(w):
    """Capture complete process costs and all single-block sweep records."""
    valid(w)
    fd, rows = ledger(
        D / "processes.tsv",
        "case layout sha256 begin_utc end_utc user sys rss_KiB minor major invol voluntary status",
    )
    with fd:
        for name, order in zip(WIKI[1:], ("DJ", "JD")):
            for label in order:
                binary = w / ("lookup-" + label)
                key = name + "-" + label
                raw = w / (key + ".tsv")
                log = D / (key + ".log")
                start = time.strftime("%FT%TZ", time.gmtime())
                with raw.open("xb") as output, log.open("xb") as err:
                    cmd = [
                        "taskset",
                        "--cpu-list",
                        "2",
                        str(binary),
                        str(w / (name + "-questions")),
                        name,
                        label,
                    ]
                    proc = subprocess.Popen(cmd, stdout=output, stderr=err)
                    pid, status, usage = os.wait4(proc.pid, 0)
                    proc.returncode = os.waitstatus_to_exitcode(status)
                    assert pid == proc.pid
                end = time.strftime("%FT%TZ", time.gmtime())
                rows.writerow(
                    [
                        name,
                        label,
                        sha(binary),
                        start,
                        end,
                        usage.ru_utime,
                        usage.ru_stime,
                        usage.ru_maxrss,
                        usage.ru_minflt,
                        usage.ru_majflt,
                        usage.ru_nivcsw,
                        usage.ru_nvcsw,
                        proc.returncode,
                    ]
                )
                with (
                    gzip.GzipFile(
                        filename=str(D / (key + ".tsv.gz")), mode="xb", mtime=0
                    ) as compressed,
                    raw.open("rb") as inp,
                ):
                    shutil.copyfileobj(inp, compressed)
                assert proc.returncode == 0, (name, label, log.read_text()[-350:])
                print(name, label, start, end, usage.ru_majflt, flush=True)


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve())
