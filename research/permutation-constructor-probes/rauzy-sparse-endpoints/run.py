"""Run frozen VM cells; completed files are never overwritten."""
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
BINARY = ROOT / "target/release/rauzy-sparse-endpoints"
FILES = sorted((REPO / "research/composition-probes/forward-slot4-parity-rescue-i9/corpora").glob("*.bz2")) + sorted((REPO / "research/pooled-division/corpora").glob("*.bz2"))
DEST = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data"
ARM = "auto" if len(sys.argv) > 2 and sys.argv[2] == "auto" else "sparse"
MODE = "bench-auto" if ARM == "auto" else "bench"
DEST.mkdir(parents=True, exist_ok=True)
for path in FILES:
    timed = DEST / f"{path.stem}-bench.csv"
    if not timed.exists():
        with timed.open("x") as output:
            subprocess.run(["taskset", "-c", "2", str(BINARY), MODE, str(path), "5"], stdout=output, check=True)
    for arm in ["dense", ARM]:
        output = DEST / f"{path.stem}-{arm}-rss.json"
        if output.exists():
            continue
        pid = os.fork()
        if pid == 0:
            fd = os.open(os.devnull, os.O_WRONLY)
            os.dup2(fd, 1)
            os.close(fd)
            os.execlp("taskset", "taskset", "-c", "2", str(BINARY), arm, str(path), "1")
        _, status, usage = os.wait4(pid, 0)
        assert os.waitstatus_to_exitcode(status) == 0
        import json
        output.write_text(json.dumps({"maxrss_kib": usage.ru_maxrss, "user_s": usage.ru_utime, "system_s": usage.ru_stime}) + "\n")
    print(f"{path.name}: complete", flush=True)
